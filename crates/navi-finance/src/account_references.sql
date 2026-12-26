-- A reference belongs to an account, never to a recycled display name.
-- Initial references also identify plans saved before the first rename.
ALTER TABLE finance_accounts ADD COLUMN reference TEXT;
UPDATE finance_accounts SET reference = name;
CREATE UNIQUE INDEX finance_account_reference ON finance_accounts(reference);
CREATE TRIGGER finance_new_account_reference AFTER INSERT ON finance_accounts
WHEN NEW.reference IS NULL
BEGIN
    UPDATE finance_accounts SET reference = CASE
        WHEN EXISTS(SELECT 1 FROM finance_accounts WHERE reference = NEW.name)
        THEN '@' || lower(hex(randomblob(16)))
        ELSE NEW.name
    END WHERE name = NEW.name;
END;
