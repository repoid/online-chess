CREATE TABLE games (
  id              UUID PRIMARY KEY,
  lifecycle_state TEXT NOT NULL CHECK (lifecycle_state IN
                    ('waiting_for_players','ready','active','finished','archived')),
  initial_fen     TEXT NOT NULL,
  current_version BIGINT NOT NULL DEFAULT 0 CHECK (current_version >= 0),
  result          TEXT NULL CHECK (result IS NULL OR result IN
                    ('white_win','black_win','draw','cancelled')),
  result_reason   TEXT NULL,
  created_at      TIMESTAMPTZ NOT NULL,
  updated_at      TIMESTAMPTZ NOT NULL,
  finished_at     TIMESTAMPTZ NULL,
  archived_at     TIMESTAMPTZ NULL,
  invitation_token_hash         BYTEA NOT NULL CHECK (octet_length(invitation_token_hash) = 32),
  invitation_token_encrypted    BYTEA NULL,
  pending_draw_offer_player_id          UUID NULL,
  pending_draw_offer_created_at_version BIGINT NULL,
  CHECK ((lifecycle_state IN ('finished', 'archived')) = (result IS NOT NULL)),
  CHECK ((pending_draw_offer_player_id IS NULL) = (pending_draw_offer_created_at_version IS NULL))
);

CREATE TABLE game_players (
  game_id   UUID NOT NULL REFERENCES games(id),
  player_id UUID NOT NULL,
  color     TEXT NOT NULL CHECK (color IN ('white','black')),
  joined_at TIMESTAMPTZ NOT NULL,
  UNIQUE (game_id, color),
  UNIQUE (game_id, player_id)
);

CREATE TABLE game_moves (
  game_id    UUID NOT NULL REFERENCES games(id),
  ply        INT  NOT NULL CHECK (ply > 0),
  uci        TEXT NOT NULL,
  san        TEXT NULL,
  created_at TIMESTAMPTZ NOT NULL,
  UNIQUE (game_id, ply)
);

CREATE TABLE game_commands (
  game_id           UUID NOT NULL REFERENCES games(id),
  player_id         UUID NOT NULL,
  command_id        UUID NOT NULL,
  payload_hash      BYTEA NOT NULL CHECK (octet_length(payload_hash) = 32),
  resulting_version BIGINT NOT NULL CHECK (resulting_version >= 0),
  ack_payload       TEXT NOT NULL,
  created_at        TIMESTAMPTZ NOT NULL,
  UNIQUE (game_id, player_id, command_id)
);

CREATE TABLE create_requests (
  player_id    UUID NOT NULL,
  command_id   UUID NOT NULL,
  payload_hash BYTEA NOT NULL CHECK (octet_length(payload_hash) = 32),
  game_id      UUID NOT NULL REFERENCES games(id),
  created_at   TIMESTAMPTZ NOT NULL,
  UNIQUE (player_id, command_id)
);

CREATE TABLE notification_outbox (
  id               BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  game_id          UUID        NOT NULL REFERENCES games(id),
  version          BIGINT      NOT NULL CHECK (version >= 0),
  kind             TEXT        NOT NULL CHECK (kind IN ('event', 'snapshot')),
  payload          TEXT        NOT NULL,
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  attempts         INT         NOT NULL DEFAULT 0,
  dispatched_at    TIMESTAMPTZ NULL,
  claimed_at       TIMESTAMPTZ NULL,
  claim_owner      TEXT        NULL,
  claim_token      UUID        NOT NULL DEFAULT gen_random_uuid(),
  claim_expires_at TIMESTAMPTZ NULL,
  UNIQUE (game_id, version, kind),
  CHECK (version <> 0 OR kind = 'event')
);

CREATE INDEX idx_outbox_head ON notification_outbox (game_id, version)
  WHERE dispatched_at IS NULL;

ALTER TABLE games
  ADD CONSTRAINT games_pending_draw_offer_player_fkey
  FOREIGN KEY (id, pending_draw_offer_player_id)
  REFERENCES game_players (game_id, player_id);