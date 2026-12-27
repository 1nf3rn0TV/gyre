-- mail is a keyed hash, never the address
CREATE TABLE accounts (mail TEXT PRIMARY KEY, made INTEGER NOT NULL, seen INTEGER NOT NULL);
-- state is "in" or "waits"; card is what the device says about itself: name, kind, public key
CREATE TABLE devices (id TEXT PRIMARY KEY, mail TEXT NOT NULL, card TEXT NOT NULL, state TEXT NOT NULL, at INTEGER NOT NULL);
CREATE INDEX devices_of ON devices (mail);
CREATE TABLE codes (ticket TEXT PRIMARY KEY, mail TEXT NOT NULL, code TEXT NOT NULL, tries INTEGER NOT NULL, at INTEGER NOT NULL);
-- when a mail went out, to keep somebody from sending thousands. who is a keyed hash as well
CREATE TABLE sent (who TEXT NOT NULL, at INTEGER NOT NULL);
CREATE INDEX sent_by ON sent (who, at);
