-- 总有效期内按循环间隔开放。旧活动沿用全时段野外结算。
ALTER TABLE operation_tasks
    ADD COLUMN scene_scope VARCHAR(12) NOT NULL DEFAULT 'field',
    ADD COLUMN repeat_seconds INT UNSIGNED NOT NULL DEFAULT 0,
    ADD COLUMN active_seconds INT UNSIGNED NOT NULL DEFAULT 0;
