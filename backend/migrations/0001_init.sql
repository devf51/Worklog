-- ไม่มีคอลัมน์คะแนน/อันดับใดๆ โดยเจตนา (ดู docs/specs)
CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE users (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  username text NOT NULL UNIQUE,
  pw_hash text NOT NULL,
  name text NOT NULL,
  role text NOT NULL CHECK (role IN ('employee','hr')),
  manager_id uuid REFERENCES users(id)
);

CREATE TABLE sessions (
  token_hash text PRIMARY KEY,
  user_id uuid NOT NULL REFERENCES users(id),
  expires_at timestamptz NOT NULL
);

CREATE TABLE items (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id uuid NOT NULL REFERENCES users(id),
  title text NOT NULL,
  started date NOT NULL,
  ended date,
  description text NOT NULL DEFAULT '',
  status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','confirmed','rejected')),
  reject_reason text,
  confirmed_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT now(),
  CHECK (status <> 'rejected' OR reject_reason IS NOT NULL)
);

CREATE TABLE files (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  item_id uuid NOT NULL REFERENCES items(id),
  stored_name text NOT NULL,
  orig_name text NOT NULL
);

CREATE TABLE summaries (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id uuid NOT NULL REFERENCES users(id),
  author_id uuid NOT NULL REFERENCES users(id),
  author_kind text NOT NULL CHECK (author_kind IN ('manager','hr')),
  body text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE summary_items (
  summary_id uuid NOT NULL REFERENCES summaries(id),
  item_id uuid NOT NULL REFERENCES items(id),
  PRIMARY KEY (summary_id, item_id)
);
