-- 管理服务只信任本机监听。旧管理员保留作历史审计关联。
DELETE s FROM sessions s JOIN accounts a ON s.account=a.id WHERE a.is_admin=1;
UPDATE accounts SET enabled=0 WHERE is_admin=1;

CREATE TABLE admin_operations (
  operation_id VARCHAR(64) CHARACTER SET ascii COLLATE ascii_bin PRIMARY KEY,
  connection_id CHAR(64) NOT NULL,
  action VARCHAR(40) NOT NULL,
  target BIGINT NOT NULL,
  reason VARCHAR(512) NOT NULL,
  request_hash BINARY(32) NOT NULL,
  outcome JSON NULL,
  at DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  INDEX operation_time(at), INDEX operations_by_target(target,at)
) ENGINE=InnoDB;

CREATE TABLE admin_snapshots (
  operation_id VARCHAR(64) CHARACTER SET ascii COLLATE ascii_bin PRIMARY KEY,
  actor BIGINT NOT NULL,
  old_state JSON NOT NULL,
  new_revision BIGINT NOT NULL,
  reverted BOOL NOT NULL DEFAULT FALSE
) ENGINE=InnoDB;

CREATE TABLE character_recycle (
  id BIGINT PRIMARY KEY, account BIGINT NOT NULL, slot SMALLINT NOT NULL,
  name VARCHAR(8) NOT NULL, school VARCHAR(32) NOT NULL, level INT NOT NULL,
  xp BIGINT NOT NULL, gold BIGINT NOT NULL, x INT NOT NULL,z INT NOT NULL,
  revision BIGINT NOT NULL, epoch INT NOT NULL, world_state LONGTEXT NULL,
  deleted_at DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  INDEX expiry(deleted_at)
) ENGINE=InnoDB;

CREATE TABLE punishments (
  id BIGINT AUTO_INCREMENT PRIMARY KEY, account BIGINT NOT NULL, actor BIGINT NULL,
  kind VARCHAR(24) NOT NULL, reason VARCHAR(512) NOT NULL, until_at DATETIME(6),
  revoked BOOL NOT NULL DEFAULT FALSE, at DATETIME(6) DEFAULT CURRENT_TIMESTAMP(6),
  INDEX by_account(account,kind,revoked)
) ENGINE=InnoDB;

CREATE TABLE server_settings (
  setting VARCHAR(64) PRIMARY KEY, content JSON NOT NULL
) ENGINE=InnoDB;
CREATE TABLE server_metrics (
  sampled DATETIME PRIMARY KEY, online_count BIGINT NOT NULL, payload JSON NOT NULL
) ENGINE=InnoDB;

-- 邮件和补偿共用持久任务，正文、附件与投递名单分开。每个角色只有一份。
CREATE TABLE operation_tasks (
  id BIGINT AUTO_INCREMENT PRIMARY KEY, kind VARCHAR(24) NOT NULL,
  title VARCHAR(128) NOT NULL, body TEXT NOT NULL, reward JSON NOT NULL, audience JSON NOT NULL,
  start_at DATETIME NOT NULL, end_at DATETIME NOT NULL, status VARCHAR(20) NOT NULL,
  at DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  INDEX schedule(status,start_at)
) ENGINE=InnoDB;
CREATE TABLE mail_recipients (
  task BIGINT NOT NULL, actor BIGINT NOT NULL, delivered DATETIME(6), seen DATETIME(6),
  claimed DATETIME(6), removed BOOL NOT NULL DEFAULT FALSE,
  PRIMARY KEY(task,actor), INDEX inbox(actor,removed,task), INDEX dispatch(task,delivered),
  FOREIGN KEY(task) REFERENCES operation_tasks(id)
) ENGINE=InnoDB;
