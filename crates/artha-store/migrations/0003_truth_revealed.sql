-- 1 once a paper run's hidden labels were revealed before the clock passed their day (docs/04 §8).
ALTER TABLE runs ADD COLUMN truth_revealed INTEGER NOT NULL DEFAULT 0;
