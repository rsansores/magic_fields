-- A host shaped like G4S Evolution: its tenant's column on every row and
-- leading every key, unversioned definitions with their rules in columns,
-- options with an archive, and records that hold the values. The crate's
-- SQL is installed before this runs.

CREATE SCHEMA raw;

CREATE TABLE raw.tenants (tenant_id uuid PRIMARY KEY);

CREATE TABLE raw.custom_fields (
    id             uuid    PRIMARY KEY,
    tenant_id      uuid    NOT NULL REFERENCES raw.tenants,
    key            text    NOT NULL,
    field_type     text    NOT NULL CHECK (field_type IN
        ('Text', 'Number', 'Date', 'DateTime', 'Boolean', 'List', 'Email', 'Phone', 'Reference')),
    regexp         text,
    min_length     int,
    max_length     int,
    is_required    boolean NOT NULL DEFAULT false,
    default_value  text,
    position       int     NOT NULL,
    decimals       boolean NOT NULL DEFAULT false,
    multi_value    boolean NOT NULL DEFAULT false,
    reference_kind text,
    max_values     smallint CHECK (max_values BETWEEN 1 AND 10),
    archived_at    timestamptz,
    UNIQUE (tenant_id, id)
);

CREATE TABLE raw.custom_options (
    id              uuid    PRIMARY KEY,
    tenant_id       uuid    NOT NULL,
    custom_field_id uuid    NOT NULL,
    position        int     NOT NULL DEFAULT 0,
    value           text    NOT NULL,
    default_value   boolean NOT NULL DEFAULT false,
    archived_at     timestamptz,
    UNIQUE (tenant_id, id),
    FOREIGN KEY (tenant_id, custom_field_id) REFERENCES raw.custom_fields (tenant_id, id)
);

CREATE TABLE raw.users (
    id        uuid PRIMARY KEY,
    tenant_id uuid NOT NULL REFERENCES raw.tenants,
    UNIQUE (tenant_id, id)
);

CREATE TABLE raw.files (
    id        uuid PRIMARY KEY,
    tenant_id uuid NOT NULL REFERENCES raw.tenants,
    UNIQUE (tenant_id, id)
);

CREATE TABLE raw.equipment (
    id        uuid PRIMARY KEY,
    tenant_id uuid NOT NULL REFERENCES raw.tenants,
    name      text NOT NULL,
    UNIQUE (tenant_id, id)
);

SELECT magic_fields_create_values(
    'raw.equipment_values', 'raw.equipment', 'raw.custom_fields', 'raw.custom_options',
    '{"user": "raw.users", "file": "raw.files"}', ARRAY['tenant_id']);

-- What the host adds to the table the crate created: a column of its own,
-- an audit trail, and row security by tenant. The crate names none of them.
ALTER TABLE raw.equipment_values
    ADD COLUMN updated_at timestamptz NOT NULL DEFAULT now();

CREATE TABLE raw.audit (
    id        bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant_id uuid NOT NULL,
    op        text NOT NULL,
    row       jsonb NOT NULL
);

CREATE FUNCTION raw.audit_row() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER AS $$
BEGIN
    INSERT INTO raw.audit (tenant_id, op, row)
    VALUES (coalesce(NEW.tenant_id, OLD.tenant_id), TG_OP, to_jsonb(coalesce(NEW, OLD)));
    RETURN NULL;
END;
$$;

CREATE TRIGGER equipment_values_audit
    AFTER INSERT OR UPDATE OR DELETE ON raw.equipment_values
    FOR EACH ROW EXECUTE FUNCTION raw.audit_row();

CREATE FUNCTION raw.touch() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.updated_at := clock_timestamp();
    RETURN NEW;
END;
$$;

CREATE TRIGGER equipment_values_touch
    BEFORE UPDATE ON raw.equipment_values
    FOR EACH ROW EXECUTE FUNCTION raw.touch();

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['custom_fields', 'custom_options', 'users', 'files', 'equipment', 'equipment_values'] LOOP
        EXECUTE format('ALTER TABLE raw.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY tenant ON raw.%I USING (tenant_id = current_setting(''host.tenant'')::uuid)', t);
    END LOOP;
END;
$$;

-- The role the application reads and writes as: neither superuser nor
-- owner, so row security holds it. Roles are the server's, so the first
-- test to run creates it.
DO $$
BEGIN
    CREATE ROLE magic_fields_host NOLOGIN;
EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL;
END;
$$;

GRANT USAGE ON SCHEMA raw TO magic_fields_host;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA raw TO magic_fields_host;
