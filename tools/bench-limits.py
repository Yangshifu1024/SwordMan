"""Linux four-CPU acceptance harness using an isolated, temporary PostgreSQL.
Use --cgroup-parent for a combined CPU and memory limit including page cache.
Without delegation, hard limits cover user address spaces only.
Run as an unprivileged user. Requires util-linux, PostgreSQL tools.
"""
import argparse
import contextlib
import os
from pathlib import Path
import resource
import signal
import subprocess
import sys
import tempfile
import time
import asyncio
from swordman_tcp import Pool

MIB = 1024**2
PG_PROCESSES, PG_MIB = 36, 192
SERVER_MIB = 8192 - PG_PROCESSES * PG_MIB


@contextlib.contextmanager
def process(cmd, env, log, stop=signal.SIGTERM):
    with open(log, "x") as output:
        child = subprocess.Popen(cmd, env=env, stdout=output, stderr=subprocess.STDOUT)
        try:
            yield child
        finally:
            if child.poll() is None:
                child.send_signal(stop)
                try:
                    child.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()


def ready(child, check):
    for _ in range(150):
        if child.poll() is not None:
            raise RuntimeError("service exited, check the run logs")
        if check():
            return
        time.sleep(.1)
    raise TimeoutError("service failed to start")


def verify(pid, cpus, mib, pg=False):
    if os.sched_getaffinity(pid) != set(cpus):
        raise RuntimeError(f"unexpected CPU affinity for {pid}")
    if resource.prlimit(pid, resource.RLIMIT_AS) != (mib*MIB,)*2:
        raise RuntimeError(f"address space limit missing for {pid}")
    if pg and resource.prlimit(pid, resource.RLIMIT_NPROC) != (PG_PROCESSES,)*2:
        raise RuntimeError("database process limit missing")


def healthy(port):
    async def probe():
        async with Pool(port) as pool:
            return await asyncio.wait_for(pool.call("mode"), 1)
    try:
        return bool(asyncio.run(probe()))
    except (OSError, asyncio.IncompleteReadError):
        return False


def sample(pg, server, cpus):
    # Some kernels omit /proc/PID/task/PID/children.
    children = []
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            if int(stat.read_text().rsplit(")", 1)[1].split()[1]) == pg:
                children.append(int(stat.parent.name))
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            continue
    if len(children)+1 > PG_PROCESSES:
        raise RuntimeError("too many PostgreSQL processes")
    rss = 0
    for pid in [pg, server, *children]:
        try:
            if pid not in (pg, server):
                verify(pid, cpus, PG_MIB, True)
            rss += int(Path(f"/proc/{pid}/statm").read_text().split()[1])
        except (FileNotFoundError, ProcessLookupError):
            if pid in (pg, server):
                raise
    return rss * os.sysconf('SC_PAGE_SIZE') / MIB


@contextlib.contextmanager
def budget(parent):
    if parent is None:
        print("Process limits only. Kernel and file cache are outside the budget.", flush=True)
        yield []
        return
    # A fresh cgroup never changes limits for other workloads. Move the
    # launching shell before exec so all service descendants inherit it.
    group = parent.resolve(strict=True) / f"swordman-{os.getpid()}"
    if not (group.parent / "cgroup.controllers").is_file():
        raise ValueError("expected a delegated cgroup v2 directory")
    group.mkdir()
    try:
        for key, value in (("cpu.max", "400000 100000"), ("memory.max", str(8192 * MIB)),
                           ("memory.swap.max", "0")):
            (group / key).write_text(value)
            if (group / key).read_text().strip() != value:
                raise RuntimeError(f"failed to apply {key}")
        print("Combined cgroup v2 budget", group, flush=True)
        yield ["sh", "-ec", 'echo $$ > "$1/cgroup.procs"; shift; exec "$@"', "launch", str(group)]
        print("memory.events", (group / "memory.events").read_text(), flush=True)
        if (group / "memory.peak").exists():
            print("peak bytes", (group / "memory.peak").read_text(), flush=True)
    finally:
        group.rmdir()


def run(args, env, tmp, prefix):
    cpus = sorted(os.sched_getaffinity(0))
    if len(cpus) < 5:
        raise RuntimeError("need four service CPUs and one for the load generator")
    service = cpus[:4]
    affinity = prefix + ["taskset", "-c", ",".join(map(str,service))]
    print("service CPUs", service, "load CPU", cpus[4], "server MiB", SERVER_MIB,
          "database processes x MiB", PG_PROCESSES, PG_MIB, flush=True)
    data = tmp + "/data"
    subprocess.run(["initdb", "-D", data, "-U", "bench", "--no-locale", "-E", "UTF8",
                    "--auth-local=trust", "--auth-host=reject"], env=env, check=True,
                   stdout=subprocess.DEVNULL)
    # A fresh user namespace isolates RLIMIT_NPROC accounting from unrelated
    # processes on the host. All database children inherit both hard limits.
    cmd = affinity + ["unshare","--map-current-user","prlimit",f"--nproc={PG_PROCESSES}",
                      f"--as={PG_MIB*MIB}", "postgres","-D",data,"-h","","-k",tmp,
                      "-p",env["PGPORT"],"-c","shared_buffers=32MB","-c","max_connections=24",
                      "-c","max_worker_processes=1","-c","max_wal_senders=0",
                      "-c","autovacuum_max_workers=1"]
    with process(cmd, env, args.output/"postgres.log", signal.SIGINT) as pg:
        ready(pg,lambda: subprocess.run(["pg_isready","-q","-d","postgres"],env=env).returncode==0)
        verify(pg.pid, service, PG_MIB, True)
        failed = []
        for n in range(args.rounds):
            for kind, seconds in [("mixed", args.mixed_seconds), ("raid", args.raid_seconds)]:
                name = f"{kind}{n+1}"
                db = name+"_test"
                subprocess.run(["createdb",db],env=env,check=True)
                url = f"postgresql://bench@127.0.0.1:{env['PGPORT']}/{db}?host={tmp}"
                settings = dict(env,DATABASE_URL=url,SWORDMAN_BIND=f"127.0.0.1:{args.port}",
                                TOKIO_WORKER_THREADS="3",MALLOC_ARENA_MAX="2")
                with process(affinity+["prlimit",f"--as={SERVER_MIB*MIB}",args.server],
                             settings,args.output/(name+".host")) as server:
                    ready(server,lambda:healthy(args.port))
                    verify(server.pid,service,SERVER_MIB)
                    cmd = ["taskset","-c",str(cpus[4]),sys.executable,"-u",
                           str(Path(__file__).with_name("test-scale.py")),str(args.port),str(seconds),
                           "100","--scenario",kind,"--fixture-db",db]
                    peak = 0
                    started = time.monotonic()
                    with process(cmd, env, args.output/(name+".log")) as load, \
                            (args.output/(name+".rss")).open("x") as rss:
                        rss.write("elapsed_s,total_mib,server_mib\n")
                        while load.poll() is None:
                            total = sample(pg.pid, server.pid, service)
                            peak = max(peak, total)
                            pages = int(Path(f"/proc/{server.pid}/statm").read_text().split()[1])
                            resident = pages * os.sysconf("SC_PAGE_SIZE") / MIB
                            rss.write(f"{time.monotonic()-started:.2f},{total:.2f},{resident:.2f}\n")
                            time.sleep(.25)
                        print(name,"peak summed RSS MiB",round(peak,1),"exit",load.returncode, flush=True)
                        if load.returncode:
                            failed.append(name)
        if failed:
            raise RuntimeError(f"failed scenarios: {failed}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output",type=Path)
    parser.add_argument("--cgroup-parent", type=Path, help="delegated cgroup v2 parent with cpu and memory enabled")
    parser.add_argument("--port",type=int,default=18101)
    parser.add_argument("--server",default="target/release/server")
    parser.add_argument("--rounds",type=int,default=3)
    parser.add_argument("--mixed-seconds", type=int, default=30)
    parser.add_argument("--raid-seconds", type=int, default=40)
    options = parser.parse_args()
    if min(options.mixed_seconds, options.raid_seconds) < 10:
        parser.error("both scenarios require at least 10 seconds")
    if options.rounds<1 or os.getuid()==0 or not __debug__:
        parser.error("use a positive round count and a non-root account with assertions enabled")
    options.output.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="swordman-",dir="/tmp") as directory:
        clean = {k:v for k,v in os.environ.items() if not k.startswith(("PG","SWORDMAN_","DATABASE_URL"))}
        with budget(options.cgroup_parent) as prefix:
            run(options, dict(clean, PGHOST=directory, PGPORT="55476", PGUSER="bench"), directory, prefix)
