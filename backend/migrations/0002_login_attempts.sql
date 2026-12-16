-- Limits how many codes can be tried per login.
ALTER TABLE login_challenges ADD COLUMN attempts INT NOT NULL DEFAULT 0;
