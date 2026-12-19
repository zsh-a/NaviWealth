-- A date is complete only at the owner's request. Membership changes
-- invalidate it; editing quantities or remapping a photo does not.
CREATE TABLE complete_meal_days (day TEXT PRIMARY KEY NOT NULL);
CREATE TRIGGER complete_day_has_meals BEFORE INSERT ON complete_meal_days
WHEN NOT EXISTS (SELECT 1 FROM meals WHERE day=NEW.day) BEGIN
    SELECT RAISE(ABORT, 'empty meal day');
END;
CREATE TRIGGER meal_added AFTER INSERT ON meals BEGIN
    DELETE FROM complete_meal_days WHERE day=NEW.day;
END;
CREATE TRIGGER meal_removed AFTER DELETE ON meals BEGIN
    DELETE FROM complete_meal_days WHERE day=OLD.day;
END;
CREATE TRIGGER meal_moved AFTER UPDATE OF day ON meals WHEN NEW.day<>OLD.day BEGIN
    DELETE FROM complete_meal_days WHERE day IN (OLD.day,NEW.day);
END;

CREATE TABLE dining_bills (
    transaction_id TEXT PRIMARY KEY NOT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE,
    diners INTEGER NOT NULL CHECK(typeof(diners)='integer' AND diners BETWEEN 1 AND 99),
    delivery INTEGER NOT NULL CHECK(delivery IN (0,1))
);
CREATE TABLE meal_payments (
    meal_id TEXT PRIMARY KEY NOT NULL REFERENCES meals(id) ON DELETE CASCADE,
    transaction_id TEXT NOT NULL REFERENCES dining_bills(transaction_id) ON DELETE CASCADE
);
CREATE INDEX meal_payments_by_bill ON meal_payments(transaction_id,meal_id);
CREATE TRIGGER empty_dining_bill AFTER DELETE ON meal_payments
WHEN NOT EXISTS (SELECT 1 FROM meal_payments WHERE transaction_id=OLD.transaction_id) BEGIN
    DELETE FROM dining_bills WHERE transaction_id=OLD.transaction_id;
END;

-- Journal edits rewrite postings in order. Changing a linked purchase to
-- another kind of transaction requires unlinking it first.
CREATE TRIGGER linked_purchase BEFORE INSERT ON finance_postings
WHEN EXISTS (SELECT 1 FROM dining_bills WHERE transaction_id=NEW.transaction_id)
AND (NEW.position>1 OR NOT (
    (NEW.amount>0 AND NEW.account LIKE '支出:%') OR
    (NEW.amount<0 AND (NEW.account LIKE '资产:%' OR NEW.account LIKE '负债:%'))
)) BEGIN
    SELECT RAISE(ABORT, 'unlink meals first');
END;
