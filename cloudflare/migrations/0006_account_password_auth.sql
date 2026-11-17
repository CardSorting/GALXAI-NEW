-- [LAYER: INFRASTRUCTURE]
-- Add salted password hash column to `accounts` for self-service platform sign-up and login.

ALTER TABLE accounts ADD COLUMN password_hash TEXT;
