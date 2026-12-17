// Generated from magic_fields by its test `the_packages_types_are_generated_from_these`: UPDATE_CONTRACT=1 rewrites it.

/**
 * The type of a field: what its values are, and the column they are kept
 * in.
 *
 * ```
 * use magic_fields::FieldType;
 *
 * assert_eq!(FieldType::DateTime.as_str(), "datetime");
 * assert_eq!(serde_json::to_string(&FieldType::MultiChoice).unwrap(), "\"multi_choice\"");
 * ```
 */
export type FieldType = "text" | "integer" | "decimal" | "boolean" | "date" | "datetime" | "email" | "phone" | "choice" | "multi_choice" | "reference" | "multi_reference";

/**
 * The value a record holds for a field, tagged with its type.
 *
 * One type for the row it is read from, the JSON an API carries and the
 * check against the field's definition (`Field::validate`).
 * JSON writes it as `{"type": …, "value": …}`: a decimal as a string (so
 * no digit is lost), a date as `YYYY-MM-DD`, a moment as RFC 3339, an
 * option by its id, a reference as `{"kind", "id"}`, several references
 * as a list of them.
 *
 * ```
 * use magic_fields::Value;
 *
 * let v: Value = serde_json::from_str(r#"{"type": "decimal", "value": "12.50"}"#).unwrap();
 * assert_eq!(v, Value::Decimal("12.50".parse().unwrap()));
 * assert_eq!(serde_json::to_string(&Value::Integer(7)).unwrap(), r#"{"type":"integer","value":7}"#);
 * ```
 */
export type FieldValue = { "type": "text", "value": string } | { "type": "integer", "value": number } | { "type": "decimal", "value": string } | { "type": "boolean", "value": boolean } | { "type": "date", "value": string } | { "type": "datetime", "value": string } | { "type": "email", "value": string } | { "type": "phone", "value": string } | { "type": "choice", "value": string } | { "type": "multi_choice", "value": Array<string> } | { "type": "reference", "value": FieldReference } | { "type": "multi_reference", "value": Array<FieldReference> };

/**
 * A row of a table the application declared as a kind of reference
 * (`Values::reference`): `user`, `file`, a
 * record of its own.
 *
 * ```
 * use magic_fields::Reference;
 * use uuid::Uuid;
 *
 * let signer = Reference::new("user", Uuid::nil());
 * assert_eq!(signer.kind(), "user");
 * ```
 */
export type FieldReference = { 
/**
 * The kind, as the application declared it.
 */
kind: string, 
/**
 * The key of the row referenced.
 */
id: string, };

/**
 * A field a record may hold a value for, as the application defines it.
 *
 * The application owns its definitions — their table, their labels, their
 * order, their versions — and builds a `Field` of each when it reads them
 * (`Definitions`). The crate needs only what checks a
 * value and decodes a row: the field's id, its key, whether it is
 * required, and its `Rules`.
 *
 * ```
 * use magic_fields::{Field, Rules, Value};
 * use uuid::Uuid;
 *
 * let plate = Field::new(Uuid::nil(), "plate", Rules::text(10)).required(true);
 * assert!(plate.validate(Some(&Value::Text("ABC-123".into())), None).is_ok());
 * assert!(plate.validate(None, None).is_err());
 * ```
 *
 * JSON writes it as its id, key and whether it is required, beside its
 * rules tagged by type — what an application hands a form that checks a
 * value before it is sent (the Vue package does, rule for rule):
 *
 * ```
 * use magic_fields::{Field, Rules};
 * use uuid::Uuid;
 *
 * let plate = Field::new(Uuid::nil(), "plate", Rules::text(10)).required(true);
 * let json = serde_json::to_string(&plate).unwrap();
 * assert_eq!(
 *     json,
 *     r#"{"id":"00000000-0000-0000-0000-000000000000","key":"plate","required":true,"type":"text","max_length":10}"#,
 * );
 * assert_eq!(serde_json::from_str::<Field>(&json).unwrap(), plate);
 * ```
 */
export type Field = { 
/**
 * Its id: the key of its row in the application's definitions.
 */
id: string, 
/**
 * The name a refusal and an integration know it by.
 */
key: string, 
/**
 * Whether a record may not be without a value for it.
 */
required?: boolean, } & ({ "type": "text", 
/**
 * The fewest characters it may have.
 */
min_length?: number, 
/**
 * The most characters it may have.
 */
max_length?: number, 
/**
 * What it must match, somewhere in it unless the pattern is
 * anchored (`^…$`).
 */
pattern?: string, } | { "type": "integer", 
/**
 * The smallest it may be.
 */
min?: number, 
/**
 * The largest it may be.
 */
max?: number, } | { "type": "decimal", 
/**
 * The smallest it may be.
 */
min?: string, 
/**
 * The largest it may be.
 */
max?: string, 
/**
 * The most digits it may have after the point, trailing zeros not
 * counted.
 */
scale?: number, } | { "type": "boolean" } | { "type": "date", 
/**
 * The earliest it may be.
 */
min?: string, 
/**
 * The latest it may be.
 */
max?: string, } | { "type": "datetime", 
/**
 * The earliest it may be.
 */
min?: string, 
/**
 * The latest it may be.
 */
max?: string, } | { "type": "email" } | { "type": "phone" } | { "type": "choice", 
/**
 * The options of the field, archived ones included.
 */
options: Array<FieldChoice>, } | { "type": "multi_choice", 
/**
 * The options of the field, archived ones included.
 */
options: Array<FieldChoice>, 
/**
 * The fewest it may hold.
 */
min?: number, 
/**
 * The most it may hold, never more than
 * [`MAX_CHOICES`](crate::MAX_CHOICES).
 */
max?: number, } | { "type": "reference", 
/**
 * The kind, as the application declared it
 * ([`Values::reference`](crate::Values::reference)).
 */
kind: string, } | { "type": "multi_reference", 
/**
 * The kind, as the application declared it
 * ([`Values::reference`](crate::Values::reference)).
 */
kind: string, 
/**
 * The fewest it may hold.
 */
min?: number, 
/**
 * The most it may hold, never more than
 * [`MAX_REFERENCES`](crate::MAX_REFERENCES).
 */
max?: number, });

/**
 * The rules of a field's type: what a value of it may be.
 *
 * Each type is one variant; a bound left `None` is no bound, though no
 * text is ever longer than `MAX_TEXT` characters and no
 * integer larger than `MAX_INTEGER` either way.
 *
 * ```
 * use magic_fields::{FieldType, Rules};
 *
 * let price = Rules::Decimal { min: Some(0.into()), max: None, scale: Some(2) };
 * assert_eq!(price.field_type(), FieldType::Decimal);
 * ```
 *
 * JSON writes them tagged by the type, as a `Value` is, each bound left
 * out when there is none, and each bound written as a value of the type
 * is (a decimal as a string, a date as `YYYY-MM-DD`, a moment as RFC
 * 3339):
 *
 * ```
 * use magic_fields::Rules;
 *
 * let price = Rules::Decimal { min: Some(0.into()), max: None, scale: Some(2) };
 * assert_eq!(
 *     serde_json::to_string(&price).unwrap(),
 *     r#"{"type":"decimal","min":"0","scale":2}"#,
 * );
 * ```
 */
export type FieldRules = { "type": "text", 
/**
 * The fewest characters it may have.
 */
min_length?: number, 
/**
 * The most characters it may have.
 */
max_length?: number, 
/**
 * What it must match, somewhere in it unless the pattern is
 * anchored (`^…$`).
 */
pattern?: string, } | { "type": "integer", 
/**
 * The smallest it may be.
 */
min?: number, 
/**
 * The largest it may be.
 */
max?: number, } | { "type": "decimal", 
/**
 * The smallest it may be.
 */
min?: string, 
/**
 * The largest it may be.
 */
max?: string, 
/**
 * The most digits it may have after the point, trailing zeros not
 * counted.
 */
scale?: number, } | { "type": "boolean" } | { "type": "date", 
/**
 * The earliest it may be.
 */
min?: string, 
/**
 * The latest it may be.
 */
max?: string, } | { "type": "datetime", 
/**
 * The earliest it may be.
 */
min?: string, 
/**
 * The latest it may be.
 */
max?: string, } | { "type": "email" } | { "type": "phone" } | { "type": "choice", 
/**
 * The options of the field, archived ones included.
 */
options: Array<FieldChoice>, } | { "type": "multi_choice", 
/**
 * The options of the field, archived ones included.
 */
options: Array<FieldChoice>, 
/**
 * The fewest it may hold.
 */
min?: number, 
/**
 * The most it may hold, never more than
 * [`MAX_CHOICES`](crate::MAX_CHOICES).
 */
max?: number, } | { "type": "reference", 
/**
 * The kind, as the application declared it
 * ([`Values::reference`](crate::Values::reference)).
 */
kind: string, } | { "type": "multi_reference", 
/**
 * The kind, as the application declared it
 * ([`Values::reference`](crate::Values::reference)).
 */
kind: string, 
/**
 * The fewest it may hold.
 */
min?: number, 
/**
 * The most it may hold, never more than
 * [`MAX_REFERENCES`](crate::MAX_REFERENCES).
 */
max?: number, };

/**
 * An option of a choice: its id, and whether it is archived — kept in the
 * values that chose it, offered for no new one. Its label and its order
 * are the application's.
 *
 * ```
 * use magic_fields::Choice;
 * use uuid::Uuid;
 *
 * assert!(Choice::archived(Uuid::nil()).is_archived());
 * assert!(!Choice::new(Uuid::nil()).is_archived());
 * assert_eq!(
 *     serde_json::to_string(&Choice::archived(Uuid::nil())).unwrap(),
 *     r#"{"id":"00000000-0000-0000-0000-000000000000","archived":true}"#,
 * );
 * ```
 */
export type FieldChoice = { 
/**
 * Its id: the key of its row in the application's options.
 */
id: string, 
/**
 * Whether it is offered for no new value.
 */
archived?: boolean, };

/**
 * A value refused for a field: the field's key, and the rule it breaks.
 *
 * What an API answers a caller, as JSON `{"field": …, "rule": …, …}`: the
 * rule's name and what it needs to be said (`{"field": "plate", "rule":
 * "too_long", "max": 10}`). The words are the application's.
 *
 * ```
 * use magic_fields::{Field, Rule, Rules, Value};
 * use uuid::Uuid;
 *
 * let plate = Field::new(Uuid::nil(), "plate", Rules::text(3));
 * let refused = plate.validate(Some(&Value::Text("ABCD".into())), None).unwrap_err();
 * assert_eq!(refused.rule(), &Rule::TooLong { max: 3 });
 * assert_eq!(
 *     serde_json::to_string(&refused).unwrap(),
 *     r#"{"field":"plate","rule":"too_long","max":3}"#,
 * );
 * ```
 */
export type FieldRefusal = { 
/**
 * The key of the field.
 */
field: string, } & ({ "rule": "required" } | { "rule": "wrong_type", 
/**
 * The field's type.
 */
expected: FieldType, 
/**
 * The value's.
 */
got: FieldType, } | { "rule": "empty" } | { "rule": "too_short", 
/**
 * The fewest it may have.
 */
min: number, } | { "rule": "too_long", 
/**
 * The most it may have.
 */
max: number, } | { "rule": "nul_character" } | { "rule": "pattern" } | { "rule": "too_small", 
/**
 * The least it may be.
 */
min: FieldValue, } | { "rule": "too_large", 
/**
 * The most it may be.
 */
max: FieldValue, } | { "rule": "too_many_decimals", 
/**
 * The most it may have.
 */
scale: number, } | { "rule": "too_precise" } | { "rule": "not_email" } | { "rule": "not_phone" } | { "rule": "unknown_choice", 
/**
 * The option.
 */
id: string, } | { "rule": "archived_choice", 
/**
 * The option.
 */
id: string, } | { "rule": "repeated_choice", 
/**
 * The option.
 */
id: string, } | { "rule": "too_few_choices", 
/**
 * The fewest it may hold.
 */
min: number, } | { "rule": "too_many_choices", 
/**
 * The most it may hold.
 */
max: number, } | { "rule": "repeated_reference", 
/**
 * The key of the row.
 */
id: string, } | { "rule": "too_few_references", 
/**
 * The fewest it may hold.
 */
min: number, } | { "rule": "too_many_references", 
/**
 * The most it may hold.
 */
max: number, } | { "rule": "reference_kind", 
/**
 * The field's kind.
 */
expected: string, } | { "rule": "reference_not_found" });

/**
 * A rule a value breaks.
 *
 * JSON writes it as its name in `rule`, beside what it needs to be said.
 *
 * ```
 * use magic_fields::{Rule, Value};
 *
 * let rule = Rule::TooLarge { max: Value::Integer(10) };
 * assert_eq!(
 *     serde_json::to_string(&rule).unwrap(),
 *     r#"{"rule":"too_large","max":{"type":"integer","value":10}}"#,
 * );
 * assert_eq!(rule.to_string(), "larger than the most allowed");
 * ```
 */
export type FieldRule = { "rule": "required" } | { "rule": "wrong_type", 
/**
 * The field's type.
 */
expected: FieldType, 
/**
 * The value's.
 */
got: FieldType, } | { "rule": "empty" } | { "rule": "too_short", 
/**
 * The fewest it may have.
 */
min: number, } | { "rule": "too_long", 
/**
 * The most it may have.
 */
max: number, } | { "rule": "nul_character" } | { "rule": "pattern" } | { "rule": "too_small", 
/**
 * The least it may be.
 */
min: FieldValue, } | { "rule": "too_large", 
/**
 * The most it may be.
 */
max: FieldValue, } | { "rule": "too_many_decimals", 
/**
 * The most it may have.
 */
scale: number, } | { "rule": "too_precise" } | { "rule": "not_email" } | { "rule": "not_phone" } | { "rule": "unknown_choice", 
/**
 * The option.
 */
id: string, } | { "rule": "archived_choice", 
/**
 * The option.
 */
id: string, } | { "rule": "repeated_choice", 
/**
 * The option.
 */
id: string, } | { "rule": "too_few_choices", 
/**
 * The fewest it may hold.
 */
min: number, } | { "rule": "too_many_choices", 
/**
 * The most it may hold.
 */
max: number, } | { "rule": "repeated_reference", 
/**
 * The key of the row.
 */
id: string, } | { "rule": "too_few_references", 
/**
 * The fewest it may hold.
 */
min: number, } | { "rule": "too_many_references", 
/**
 * The most it may hold.
 */
max: number, } | { "rule": "reference_kind", 
/**
 * The field's kind.
 */
expected: string, } | { "rule": "reference_not_found" };
