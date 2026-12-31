-- 定时活动的倍率与附件分离。重复任务以原任务、北京时间日期去重。
ALTER TABLE operation_tasks
    ADD COLUMN rates JSON NULL,
    ADD COLUMN recurring BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN source_task BIGINT NULL,
    ADD COLUMN reward_day DATE NULL,
    ADD UNIQUE KEY day_once (source_task,reward_day);
CREATE TABLE admin_connections (
    connection_id CHAR(64) PRIMARY KEY,
    opened DATETIME(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    closed DATETIME(6),
    INDEX by_time(opened)
) ENGINE=InnoDB;
