-- A host shaped like Task-it's activities: a field's identity is stable
-- (activity_fields) and what each version of a template says of it —
-- required or not, its bounds — is the version's (activity_version_fields).
-- Its values are answers, kept per execution. No tenant, no leading column.
-- The crate's SQL is installed before this runs.

CREATE TABLE activity_fields (
    id             uuid PRIMARY KEY,
    key            text NOT NULL UNIQUE,
    field_type     text NOT NULL,
    reference_kind text
);

CREATE TABLE activity_versions (
    id uuid PRIMARY KEY
);

CREATE TABLE activity_version_fields (
    version_id uuid    NOT NULL REFERENCES activity_versions,
    field_id   uuid    NOT NULL REFERENCES activity_fields,
    label      text    NOT NULL,
    required   boolean NOT NULL,
    min_value  bigint,
    max_value  bigint,
    PRIMARY KEY (version_id, field_id)
);

CREATE TABLE activity_field_options (
    id          uuid PRIMARY KEY,
    field_id    uuid NOT NULL REFERENCES activity_fields,
    label       text NOT NULL,
    archived_at timestamptz
);

CREATE TABLE people (id uuid PRIMARY KEY);

CREATE TABLE activity_executions (
    id         uuid PRIMARY KEY,
    version_id uuid NOT NULL REFERENCES activity_versions
);

SELECT magic_fields_create_values(
    'activity_answers', 'activity_executions', 'activity_fields', 'activity_field_options',
    '{"person": "people"}');
