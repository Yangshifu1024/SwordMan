$ErrorActionPreference = 'Stop'

# Link the icon into the game itself, including the portable ZIP build.
$kits = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots').KitsRoot10
$rc = Get-ChildItem "$kits\bin\*\x64\rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
if (!$rc) { throw 'Windows SDK resource compiler not found' }

New-Item -ItemType Directory -Force target | Out-Null
'1 ICON "packaging/windows/SwordMan.ico"' | Set-Content target/swordman.rc -Encoding ascii
& $rc.FullName /nologo /fo target\swordman.res target\swordman.rc
if ($LASTEXITCODE) { throw 'Failed to compile the Windows icon' }

cargo +stable rustc --release --locked --bin swordman -- -C "link-arg=$PWD\target\swordman.res"
if ($LASTEXITCODE) { throw 'Failed to build SwordMan' }
