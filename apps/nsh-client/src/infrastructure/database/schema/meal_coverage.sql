-- Keep historical owner confirmations in backups, independent of future edits.
-- New coverage is derived from meals and has no stored flag.
DROP TRIGGER meal_added;
DROP TRIGGER meal_removed;
DROP TRIGGER meal_moved;
DROP TRIGGER complete_day_has_meals;
ALTER TABLE complete_meal_days RENAME TO meal_confirmation_history;
