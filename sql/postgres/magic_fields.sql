-- magic_fields: the function that creates the table of the values of a
-- kind of record's custom fields. The crate owns no table and no schema:
-- the application runs this file from a migration of its own (or calls
-- `magic_fields::install`), then calls the function there, once per table
-- of values. Running the file again replaces the function, and changes no
-- table it created.

CREATE OR REPLACE FUNCTION magic_fields_create_values(
    p_table      text,
    p_owner      regclass,
    p_fields     regclass,
    p_options    regclass,
    p_references jsonb  DEFAULT '{}',
    p_leading    text[] DEFAULT '{}',
    p_key        text   DEFAULT 'id'
) RETURNS void LANGUAGE plpgsql AS $fn$
DECLARE
    v_schema  text;
    v_name    text;
    v_table   text;
    v_lead    text := '';
    v_columns text := '';
    v_values  text := 'value_text, value_num, value_date, value_ts, value_bool, value_option_id';
    v_keys    text := '';
    v_indexes text[] := ARRAY[
        'text', 'value_text', 'num', 'value_num', 'date', 'value_date',
        'ts', 'value_ts', 'bool', 'value_bool', 'option', 'value_option_id'];
    v_column  text;
    v_kind    text;
    v_target  text;
    v_ref     regclass;
    i         int;

BEGIN
    IF p_table !~ '^([a-z_][a-z0-9_]*\.)?[a-z_][a-z0-9_]*$' THEN
        RAISE EXCEPTION 'magic_fields: % is no table name: lower-case letters, digits and _, optionally after a schema', p_table;
    END IF;
    IF position('.' IN p_table) > 0 THEN
        v_schema := split_part(p_table, '.', 1);
        v_name := split_part(p_table, '.', 2);
    ELSE
        v_schema := current_schema();
        v_name := p_table;
    END IF;
    -- Every constraint and index is named after the table, and a name
    -- PostgreSQL would cut at 63 characters could name two at once: the
    -- table's name is at most 40, and with a kind of reference's, its
    -- foreign key's (<table>_ref_<kind>_fkey) at most 63.
    IF length(v_name) > 40 THEN
        RAISE EXCEPTION 'magic_fields: a table of values has a name of at most 40 characters, and % has %',
            v_name, length(v_name);
    END IF;
    v_table := format('%I.%I', v_schema, v_name);

    -- The application's leading columns (a tenant's, say), typed as the
    -- owner's: every foreign key and every index of a type starts with
    -- them.
    FOREACH v_column IN ARRAY p_leading LOOP
        v_columns := v_columns || format('%I %s NOT NULL, ', v_column,
            magic_fields_column_type(p_owner, v_column));
        v_lead := v_lead || format('%I, ', v_column);
    END LOOP;

    v_columns := v_columns || format(
        'owner_id %s NOT NULL, field_id %s NOT NULL, '
        'ordinal smallint NOT NULL DEFAULT 0 CHECK (ordinal >= 0), '
        'value_text text, value_num numeric, value_date date, value_ts timestamptz, '
        'value_bool boolean, value_option_id %s, ',
        magic_fields_column_type(p_owner, p_key),
        magic_fields_column_type(p_fields, p_key),
        magic_fields_column_type(p_options, p_key));

    v_keys := format(
        'CONSTRAINT %I FOREIGN KEY (%sowner_id) REFERENCES %s (%s%I) ON DELETE CASCADE, '
        'CONSTRAINT %I FOREIGN KEY (%sfield_id) REFERENCES %s (%s%I), '
        'CONSTRAINT %I FOREIGN KEY (%svalue_option_id) REFERENCES %s (%s%I)',
        v_name || '_owner_fkey', v_lead, p_owner, v_lead, p_key,
        v_name || '_field_fkey', v_lead, p_fields, v_lead, p_key,
        v_name || '_option_fkey', v_lead, p_options, v_lead, p_key);

    FOR v_kind, v_target IN SELECT key, value FROM jsonb_each_text(p_references) ORDER BY key LOOP
        IF v_kind !~ '^[a-z][a-z0-9_]{0,39}$' THEN
            RAISE EXCEPTION 'magic_fields: % is no kind of reference: a lower-case letter, then letters, digits and _, 40 at most', v_kind;
        END IF;
        IF length(v_name) + length(v_kind) + length('_ref__fkey') > 63 THEN
            RAISE EXCEPTION 'magic_fields: % and the kind of reference % name a foreign key %_ref_%_fkey longer than 63 characters',
                v_name, v_kind, v_name, v_kind;
        END IF;
        v_ref := v_target::regclass;
        v_column := format('value_%s_id', v_kind);
        v_columns := v_columns || format('%I %s, ', v_column, magic_fields_column_type(v_ref, p_key));
        v_values := v_values || ', ' || quote_ident(v_column);
        v_keys := v_keys || format(', CONSTRAINT %I FOREIGN KEY (%s%I) REFERENCES %s (%s%I)',
            v_name || '_ref_' || v_kind || '_fkey', v_lead, v_column, v_ref, v_lead, p_key);
        v_indexes := v_indexes || ARRAY['ref_' || v_kind, v_column];
    END LOOP;

    EXECUTE format(
        'CREATE TABLE %s (%s'
        'CONSTRAINT %I PRIMARY KEY (owner_id, field_id, ordinal), '
        'CONSTRAINT %I CHECK (num_nonnulls(%s) = 1), %s)',
        v_table, v_columns, v_name || '_pkey', v_name || '_one_value_check', v_values, v_keys);

    -- A partial index per column of a type: a listing filtered by a field
    -- reads the index of its type, its leading columns first.
    FOR i IN 1 .. array_length(v_indexes, 1) BY 2 LOOP
        EXECUTE format('CREATE INDEX %I ON %s (%sfield_id, %I) WHERE %I IS NOT NULL',
            v_name || '_' || v_indexes[i], v_table, v_lead, v_indexes[i + 1], v_indexes[i + 1]);
    END LOOP;

    EXECUTE format('COMMENT ON TABLE %s IS %L', v_table, format(
        'The values of the custom fields of the rows of %s (magic_fields): a row per value, '
        'in the column its type keeps; a multiple choice a row per option, several references '
        'a row per row referenced.', p_owner));
END;
$fn$;

COMMENT ON FUNCTION magic_fields_create_values(text, regclass, regclass, regclass, jsonb, text[], text) IS
    'magic_fields: creates p_table, the values of the custom fields of the rows of p_owner, '
    'defined in p_fields, with the options of p_options; p_references names the table of each '
    'kind of reference; every foreign key and index starts with the p_leading columns.';

CREATE OR REPLACE FUNCTION magic_fields_column_type(p_table regclass, p_column text)
RETURNS text LANGUAGE plpgsql STABLE AS $fn$
DECLARE
    v_type text;
BEGIN
    SELECT format_type(a.atttypid, a.atttypmod) INTO v_type
      FROM pg_attribute a
     WHERE a.attrelid = p_table AND a.attname = p_column AND a.attnum > 0 AND NOT a.attisdropped;
    IF v_type IS NULL THEN
        RAISE EXCEPTION 'magic_fields: % has no column %', p_table, p_column;
    END IF;
    RETURN v_type;
END;
$fn$;

COMMENT ON FUNCTION magic_fields_column_type(regclass, text) IS
    'magic_fields: the type of a column, refusing one that is not there.';
