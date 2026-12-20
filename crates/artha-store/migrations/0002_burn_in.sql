-- The burn-in summary of a run (docs/11 §8), JSON of `BurnInSummary`; NULL without burn-in.
ALTER TABLE runs ADD COLUMN burn_in TEXT;
