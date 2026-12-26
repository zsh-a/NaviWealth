-- Plans are instructions for projections only. They never schedule journal writes.
CREATE TABLE finance_account_plans (
    account TEXT PRIMARY KEY NOT NULL REFERENCES finance_accounts(name),
    funding TEXT REFERENCES finance_accounts(name),
    terms TEXT NOT NULL
);
