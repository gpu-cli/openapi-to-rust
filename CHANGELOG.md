# Changelog

All notable changes are recorded here. This project follows semantic versioning,
with one pre-1.0 qualification: a minor release may change generated Rust APIs
when correcting output that was wrong or incomplete on the wire.

## [Unreleased]

### Added

- Opt-in `generator.non_exhaustive_enums` marks generated string and union
  model enums as non-exhaustive for downstream Rust matches (#125).
- Opt-in `generator.extensible_enums` preserves unknown strings in multi-value
  enums. Named overrides can keep individual enums closed or open singleton
  enums and const tags (#126).
- `jiff` is a `[generator.types]` strategy for `date_time` and `date`. The
  default stays `chrono` (#134).
- Opt-in `generator.union_from_impls` generates `From` implementations for
  union variants with an unambiguous payload type (#141).
- `validate` accepts `--quiet` and `--json` (#30).
- `generate` prints `cargo add` commands equivalent to `REQUIRED_DEPS.toml` (#31).
- A Nix flake exposes the CLI and a development shell (#135).
- Generated servers decode nested form bodies and query parameters declared with
  `style: deepObject`, such as `items[0][price]=p_1`, using the schema to choose
  each value's type. 586 of the 587 operations in the bundled Stripe
  spec now generate a server.

### Fixed

- `generator.non_exhaustive_enums` now also marks HTTP client parameter enums
  and per-operation error enums, which a newer spec can extend just like model
  enums (#132).
- Generated Axum responses answer `500` when a JSON body fails to serialize. The
  serializer's error text was previously sent with the declared status (#128).
- With request validation enabled, generated Axum multipart handlers reject
  malformed, oversized, and non-multipart requests with the documented
  `application/problem+json` profile. A part that exceeds the body limit is now
  `413`, not `400` (#129).
- `http_client.timeout_seconds` now takes effect. It was parsed but ignored, so
  **an existing setting starts limiting buffered calls after regeneration**.
  Streaming methods and caller-supplied clients are exempt (#138). When retries
  are also configured, a timed-out call is sent again, **including `POST`**; see
  the README before regenerating.
- Generated clients send nested `style: deepObject` form fields as bracketed keys.
  Setting such a field previously failed with a serialization error.
- `style: deepObject` query parameters that hold an array or a union are typed.
  **This changes generated client signatures**: Stripe's `expand` is now
  `Vec<String>` instead of a pre-encoded string.
- Multipart requests work when retries are configured. They are sent once,
  because their bodies cannot be replayed (#139).
- Generated servers use the spec's model when its name matches a type the server
  modules define or import, such as `ProblemDetails`, `StatusCode`, or an
  operation's own `SearchQuery` (#140).
- Request validation reports the constraint a nullable value broke, such as
  `min_length`, instead of `any_of` (#142).
- Descriptions containing indented or unlabelled code blocks no longer become
  failing doctests, and labelled code blocks render correctly (#137).
- `REQUIRED_DEPS.toml` enables specta's `serde_json` feature for struct fields
  that hold free-form JSON.

### Security

- The locked dependencies used by `cargo install --locked` move past published
  advisories in `rustls`, `rustls-webpki`, `webpki-root-certs`, `quinn-proto`,
  `quinn-udp`, `serde_json`, `url`, `tokio`, `rustix`, and `anyhow`.

## [0.26.0] - 2026-12-02

### Added

- Opt-in extensible discriminated unions preserve unknown string tags and their
  full JSON payloads with global and per-union settings (#124).

## [0.25.0] - 2026-11-30

### Added

- Opt-in `server.raw_response_operations` passes through complete Axum success
  responses so handlers can stream downloads and set response headers (#123).
- Opt-in `generator.derives.models` adds derives to all generated model structs
  and enums, including inline models and payload unions (#120).

### Fixed

- Nullable string enums no longer turn JSON null entries into a `NullValue`
  string variant. Literal `"null"` strings remain supported, and enum names and
  descriptions stay aligned when null entries are removed. Empty string enums
  remain uninhabited and generate compilable string-conversion methods (#119).
- Request builder documentation names its model instead of emitting a template
  placeholder. Builder setters and undiscriminated `oneOf` deserializers no
  longer trigger default `double_must_use` and `collapsible_if` Clippy lints (#121).

## [0.24.0] - 2026-11-11

### Added

- Opt-in `generator.non_exhaustive_models` and `--non-exhaustive-models`
  make generated object structs extensible. Models with required fields get
  constructors, including nested, required-only and flattened-union models;
  ordinary all-optional models and empty object compositions retain `Default`.
  Existing output is unchanged
  when disabled.
- Generated Axum servers emit the response headers a Response Object
  declares. A response with `headers` gets a `{Enum}{Variant}Headers` struct
  as its variant's last field (`String` when required, `Option<String>`
  otherwise, `Vec<String>` for `array` schemas and always for `Set-Cookie`,
  one header line per value), and `into_response` appends them; an invalid
  value yields a 500. Header `$ref`s to `#/components/headers` resolve, a
  declared `Content-Type` is ignored as the specification requires, and
  header names that are not HTTP tokens fail generation. Responses without
  declared headers generate exactly as before. Header struct names receive a
  numeric suffix when needed to avoid model and other generated type names.

### Fixed

- Generated clients format string cookie parameters through `.as_ref()`;
  they are `impl AsRef<str>`, which is not `Display`, so any operation with
  a string cookie parameter previously failed to compile.
- Publish documentation at all six generated Axum Problem Details type URIs
  so existing validation error links resolve (#109). Website builds now check
  that every emitted problem URI has a page. Document response middleware for
  customizing the existing public validation error profile.
- An object schema whose `allOf` holds only `if`/`then`/`else` rules now
  generates as its struct instead of `serde_json::Value`, so a discriminated
  `oneOf` with it as a branch stays tagged (#111). Conditional-only members are
  value rules and no longer shape the composed type, and an owner's own
  `properties` are kept when its `allOf` has a single `$ref` or untyped member.
- Error variants that wrap a source with `#[from]` no longer repeat it in their
  message, so error-chain reporters print each cause once (#112). This covers
  generated `HttpError::{Network, Middleware}` and `StreamingError::Json`, plus
  this crate's `GeneratorError`, `HttpError`, and `server` edit errors. Use
  `std::error::Error::source()` (or a chain reporter such as `anyhow`'s `{:#}`)
  to show the cause; the CLI and playground now render the full chain.

## [0.23.0] - 2026-10-25

### Added

- Wildcard-only client request bodies gain additive `*_with_content_type()`
  methods and operation-builder `.content_type()` setters (#108). A present
  body requires a valid concrete media type matching a declared range; the
  per-call header overrides configured values. Optional absent bodies keep
  their bodyless behavior. HTTP, SSE, and live response variants share the
  same handling. The README now shows how to enable, regenerate, and call
  operation builders, including the strict optional-value threshold.
- Opt-in `[generator.derives].string_enums` and
  `[generator.derives.types]` add derive traits to generated models and HTTP
  parameter enums (#106). Group and per-type additions combine with existing
  derives, including ordering and hashing for map keys. Qualified custom macro
  paths are supported; consumers supply their dependencies. Defaults preserve
  existing output and wire behavior.

### Changed

- `GeneratorConfig` and `config::GeneratorSection` expose a new `derives` field
  of type `DerivesConfig`. Callers using exhaustive Rust struct literals must
  initialize it; `GeneratorConfig { ..Default::default() }` needs no change.

### Fixed

- Corpus round-trip validation compiles schema validators on demand with a
  bounded cache instead of retaining a validator for every JSON node. Binary
  schema detection also reuses shared reference visits. This reduces the
  Stripe planner's observed memory footprint from 16.2 GiB to under 600 MB
  while preserving its schema and sample coverage. Scratch conformance crates
  omit debug and incremental artifacts, and log compilation and round-trip
  stages separately. Full-tier CI reserves swap headroom and logs memory
  pressure, with four disjoint corpus shards to limit retained build artifacts;
  manual runs can select individual specs for reproduction.
- An object that pairs shared fields with a union, through `allOf` or as
  sibling `properties` and `anyOf`/`oneOf`, no longer turns a `required` name
  declared only by the union's branches into a required `serde_json::Value`
  field on the shared struct. The branch keeps the typed field and its own
  optionality. Cloudflare's DNS record responses list `data` as required
  although only some record types carry it, so A and MX records failed to
  deserialize, and `name`, `content` and `ttl` were untyped.
- An `allOf` whose members repeat the same union, differing only in
  annotations such as `description`, resolves to that union instead of failing
  with "intersects multiple union members". The current Cloudflare spec
  restates its Workers Observability filter union inline next to a `$ref` to
  it, which stopped the whole spec from generating. Members that are different
  unions still fail with that diagnostic. Assertion data such as
  `dependentRequired` is preserved, and `type: object` is ignored only when
  every union branch explicitly requires an object. Object types, fields and
  required names declared beside `allOf` survive when deduplication leaves a
  single member.

## [0.22.0] - 2026-10-06

### Added

- Path parameters declared with `allowReserved: true` serialize with RFC 6570
  reserved expansion: `:`, `@`, `[`, `]` and the sub-delimiters stay literal
  and existing `%XX` triples pass through, while `/`, `?` and `#` remain
  percent-encoded as path templating requires. A server that routes on the
  literal form, such as `GET /prices/XLON:LLOY`, can now be described without
  the client sending `%3A`. This is OpenAPI 3.2 behavior, also supported as a
  compatibility extension for 3.0/3.1 specs, where the standard defines
  `allowReserved` only for query parameters. Default path encoding is unchanged.
- Analysis exposes `ParameterInfo::allow_reserved`. Callers constructing
  `ParameterInfo` directly must initialize the new field.

### Fixed

- Low-level client generation includes the reserved path encoder with operation
  methods, so composing the public client-generation helpers works for path
  parameters with `allowReserved: true`.

## [0.21.0] - 2026-10-06

### Added

- Generated `HttpClient::with_client(reqwest::Client)` accepts a preconfigured
  transport for custom TLS identities, trusted roots, proxies, timeouts, and
  default headers on HTTP and SSE requests (#99). When retry or tracing is
  generated, `with_client_and_config` also accepts the existing middleware
  configuration arguments. Existing constructors and defaults are preserved.
  Operations whose Rust names collide with the new constructors receive the
  existing numeric collision suffix.

## [0.20.0] - 2026-10-04

### Added

- An operation marked `deprecated: true` generates client methods marked
  `#[deprecated]`, its builder entry point included, so calling one warns. A
  builder's `send`, which calls the method on the caller's behalf, doesn't
  (#95).

### Changed

- A file field of a typed multipart request body is a `MultipartFile`, which
  carries its content in the `types.binary` carrier together with its own
  filename and content type, and converts from that content. This replaces
  the `*_with_multipart_filenames` methods and the builders'
  `with_multipart_filenames` setters added in 0.19.0, which are removed: a
  filename now travels with its file, so single files and lists name their
  parts the same way, and every file part can set its content type. A file's
  own content type wins over a single media type declared in
  `encoding.<field>.contentType`. The generated server fills in a
  `MultipartFile`'s filename and content type from the part it receives. A
  null item of a list of files, or of any list, is no part, as a null field
  is none. A schema whose type is named `MultipartFile` keeps its name, and
  the file type takes the first free one of `MultipartFile2`, `MultipartFile3`
  and so on, which `SchemaAnalysis::multipart_file_type` records. The
  bindings metadata loses its `multipart_filenames` flag (#87).

### Fixed

- Raw response streams are explicitly `'static` and do not capture borrowed
  client or request inputs, so they can be moved into spawned tasks (#85).
- An operation that declares no 2xx response no longer generates a second
  `else if status.is_success()` branch after its success guard, which is
  `status.is_success()` itself. The branch couldn't be reached, and clippy's
  deny-by-default `ifs_same_cond` rejected the generated client (#89).
- A union whose branches only list required properties is a constraint on the
  object, not a variant of it, also when a branch restates `type: object`.
  An `allOf` of two of them (Cloudflare's "at least one of `to`, `cc` or
  `bcc`, and of `text` or `html`") no longer fails generation as intersecting
  multiple union members, and one beside a real union leaves that union the
  variant (#88).
- Operation builders take a request body that declares variants beside its
  properties (`properties` with a `oneOf`) as an argument. Its generated struct
  carries the variant in a required field, so it has no `Default` or
  required-properties constructor, which the builder called and failed to
  compile on (#86).
- Enum values whose names collide once converted to an identifier are
  numbered without an underscore after a letter: `"amber-strict"` and
  `"amber+strict"` are `AmberStrict` and `AmberStrict2`, not `AmberStrict_2`,
  which `rustc`'s `non_camel_case_types` lint warned on. After a digit the
  underscore stays, so `"v1"` and `"V1"` are `V1` and `V1_2`. This renames
  those variants in schema and parameter enums (#89).
- A `multipart/form-data` field that is an object, a union of objects or
  arbitrary JSON is sent as one JSON part, typed `application/json`, instead of
  the generated method returning `HttpError::Config` before sending anything.
  A single media type in `encoding.<field>.contentType` is now the type of
  any part, such as `image/png` on a binary field or another JSON type on an
  object. A list of media types, or a range such as `image/*`, is the set the
  server accepts, so the part gets none (#87).
- A `multipart/form-data` field that is a list is sent as one part per item
  under the field's name: files as `Vec<MultipartFile>`, each with its own
  filename and content type, scalars as text and objects as JSON. Lists
  returned `HttpError::Config` before sending anything. A union of text and
  bytes, such as Cloudflare's KV `value`, was a `String`, so it couldn't send
  bytes; it's a `MultipartFile` now and can send either. Uploading a Worker's
  modules, which Cloudflare matches by filename under the one part name
  `files`, now works (#87).

## [0.19.0] - 2026-09-26

### Added

- Typed multipart client operations expose request-local filename overrides,
  including builder setters and response variants. Overrides use OpenAPI wire
  names and support both byte and conservative string binary mappings.
- Generated clients retain every supported successful response representation.
  Additive methods expose alternate JSON/text/binary bodies, live binary chunks,
  and raw or parsed SSE without replacing existing preferred methods or the
  configured SSE reconnection transport. Different schemas at different success
  statuses receive explicit status-specific methods.
- OpenAPI Overlay 1.1 preprocessing supports ordered RFC 9535 JSONPath
  updates, copies, and removals. Configure `generator.overlays` or repeat
  `--overlay`; optional `effective_spec`/`--effective-spec` materializes the
  transformed document and participates in `--check` and `--dry-run`.
- Optional versioned `bindings.json` describes emitted model and HTTP-client
  symbols, exact signatures, source operation locations, and response modes.
  Enable `generator.bindings_metadata` or `--bindings-metadata`. The additive
  library API `generate_all_with_bindings` returns output and metadata while
  retaining the existing `GenerationResult` shape. Initial metadata coverage
  rejects dedicated configured streaming, server, and registry generation.

### Fixed

- Effective-document validation and generated default server URLs now run after
  schema extensions and overlays, so preprocessing and generation agree.
- Alternate JSON response schemas remain reachable when models are pruned.
- Client method, argument, builder, and transport-variant names share allocation,
  including collisions involving body parameters and filename overrides.

### Breaking changes

#### Library API

- `GeneratorConfig`, configuration generator sections, `SchemaAnalysis`, and
  `OperationResponse` gained public fields for preprocessing, metadata, source
  locations, and complete response representations. Downstream exhaustive struct
  literals must include those fields. Prefer default-based configuration and
  construct analyses with `SchemaAnalyzer`.

## [0.18.0] - 2026-09-25

### Breaking changes

#### Generated Rust API

- Properties with nullable `anyOf` branches, or a `oneOf` with exactly one
  nullable branch, now preserve that nullability in generated Rust types. A
  required field may change from `T` to `Option<T>`; an optional field may
  change from `Option<T>` to `Option<Option<T>>` so missing and explicit `null`
  remain distinct. Regenerate clients and update affected constructors and
  field access.

### Fixed

- Generated union deserializers no longer reject a branch whose re-encoding
  differs from the input only by wire-equivalent forms: an integer in a
  `number` field (`1` re-encoded as `1.0`) or an explicit `null` for an
  optional field that is skipped on output. Exact matches still take
  precedence, so values that decoded before keep their branch. This
  unblocks every record of the Cloudflare DNS API.
- Required nullable union properties now accept an explicit JSON `null`,
  including Cloudflare responses with a nullable `result` field.

## [0.17.0] - 2026-09-14

### Breaking changes

#### Library API

- `type_mapping::DepRequirement` gained the public field `target`, which scopes a
  requirement to a Cargo target cfg. Downstream public-struct literals must
  include it; use `DepRequirement::for_target` to set it. `GenerationResult`'s
  `required_deps` can now contain target-scoped entries.

#### Generated Rust API

- Every generated client's `REQUIRED_DEPS.toml` gains `futures-util`, and
  clients configured with SSE and/or retry also gain a
  `[target.'cfg(target_arch = "wasm32")'.dependencies]` table. Regenerate and
  re-merge the fragment. The SSE runtime additionally re-exports the
  `BoxSseStream<T>` alias, and its stream type is `Send` on native targets but
  not on wasm32.

### Fixed

#### Generated Rust API

- Generated HTTP clients now compile for `wasm32-unknown-unknown`, including
  the opt-in SSE runtime and retry middleware. Previously:
  - the bounded response reader used `reqwest::Response::chunk()`, which exists
    only on reqwest's native backend; under `trunk serve`/WASM every generated
    client failed with `no method named chunk found for struct Response`. The
    reader now buffers through `bytes_stream()`, available on both targets
    behind reqwest's `stream` feature.
  - the SSE runtime's `Pin<Box<dyn Stream + Send>>` signatures and
    `#[async_trait]` (which implies `Send` futures) cannot be satisfied by the
    browser `fetch` body. It now emits a cfg-split `BoxSseStream<T>` alias and
    `#[cfg_attr(..., async_trait(?Send))]`: native streams stay `Send`, wasm
    streams are single-threaded.
  - retry pulls `retry-policies`→`rand`→`getrandom 0.4`, which rejects wasm32
    without `wasm_js`.

  The native dependency set is unchanged; the extra wasm-only features are
  target-scoped. See issue #74.

#### Tooling

- `scripts/gen-diff.sh` builds the base generator into its own target dir. The
  base and head generators share one package identity, so a restored build cache
  could make the head crate look fresh after the base build overwrote the shared
  artifact; `gen-diff` then reported "no change" while the manifest gate saw
  stale output.

### Added

- `generated_wasm_client_test` compiles a generated client for
  `wasm32-unknown-unknown` on CI, covering default, retry, SSE, and SSE+retry
  configurations on both wasm32 and native. It is the only automated check that
  catches the regressions above. The `test` job installs the wasm32 target so
  the test cannot silently skip.

## [0.16.0] - 2026-09-08

### Breaking changes

#### Generated Rust API

- Union members that carry an unconstrained or bare `type: object` schema now
  generate `BTreeMap<String, serde_json::Value>` instead of
  `serde_json::Value` or an empty struct, and a struct whose schema states
  `additionalProperties: false` rejects undeclared keys when it appears as a
  union branch. Both correct payloads the previous output silently dropped or
  routed to the wrong variant; regenerate and update the affected field types
  and constructors. See the *Fixed* entries below for what changed and why.

#### Library API

- `analysis::SchemaAnalysis` gained `untagged_union_branches`, the set of
  schemas reachable as a branch of an untagged union. Downstream public-struct
  literals must include the new field.

### Added

- `scripts/gen-diff.sh <base-ref>` shows what a generator change does to the
  code emitted for the pinned corpus. Generation is byte-deterministic and the
  specs are pinned, so the earlier output is rebuilt on demand — the generator
  at that ref is built in a throwaway worktree, both corpora are regenerated,
  and the run reports per-spec churn plus any public item that appeared or
  disappeared, with full diffs under `tmp/gen-diff/report/`. Nothing generated
  is checked in; the base side is cached per commit.
- `tests/corpus-manifest.txt` records one hashed line per generated file across
  the corpus, so a change that moves real-world output cannot land unnoticed.
  The `Generated by openapi-to-rust vX.Y.Z` stamp is normalized away, so a
  version bump alone never touches the manifest.
- `scripts/spec-compile.sh` and the corpus tooling now emit the generator config
  from one shared definition, so the code the manifest hashes cannot drift from
  the code the compile gate checks.
- CI diffs the corpus on every pull request: the per-spec table lands in the job
  summary, the full diffs upload as an artifact, and the manifest is verified
  against the corpus that run already generated. Pushes to `main` verify the
  manifest on its own. Both cover types and client output; server scaffolding
  has no uniform corpus pass yet.

### Changed

- The test suite runs under [nextest](https://nexte.st): `cargo nextest run
  --all-features`, which cut a warm local run from 11m40s to 7m25s by running
  each test in its own process rather than one process per test binary.
  Contributors need `cargo install cargo-nextest --locked`. Doctests keep going
  through the built-in harness (`cargo test --doc --all-features`) because
  nextest cannot run them — `cargo nextest run` alone would skip all seven
  without saying so.

### Fixed

- A struct whose schema states `additionalProperties: false` rejects undeclared
  keys when it is a branch of an untagged union. `#[serde(untagged)]` takes the
  first branch that deserializes, so a closed struct whose fields are all
  optional matched *any* object, won the branch ahead of the one that actually
  accepts the value, and dropped the extra keys — `{"free": "shape"}` came back
  as `{}`. Only a stated `additionalProperties: false` in union-branch position
  is tightened: an omitted keyword leaves the object open in JSON Schema, and a
  closed struct outside any union has no branch to lose, so both stay tolerant
  of keys they do not declare and generated clients keep working when a server
  adds a field. Across six large corpus specs this affects 83 of 19,369 structs.
- A union branch that declares `type: object` no longer claims values that
  belong to a later branch. `serde_json::Value` matches every JSON shape, so
  with `anyOf: [{type: object}, {type: string}]` a JSON string deserialized
  into the object branch and never reached `String(String)`. Such a branch now
  carries a `BTreeMap<String, serde_json::Value>`, which is equally lossless
  and matches only objects. A branch that declares no type at all (`{}`,
  `true`, `{nullable: true}`) genuinely admits any JSON and still generates
  `serde_json::Value`.
- The `object` member of a `type: [...]` union keeps arbitrary keys. All members
  of such a union share one schema, so the object member may carry no object
  shape at all; it was projected as a closed, empty struct, which deserialized
  any object and then serialized it back as `{}`. An unconstrained member now
  generates a `BTreeMap<String, serde_json::Value>` carrier, which still
  matches only objects, so the other members keep their own variants. Members
  the spec does shape (`properties`, `required`, `additionalProperties`,
  `minProperties`/`maxProperties`, and the rest) keep their generated structs
  (#70).

## [0.15.0] - 2026-08-28

### Breaking changes

#### Generated Rust API

- Optional, nullable properties now generate `Option<Option<T>>` so Serde can
  distinguish a missing key (`None`) from an explicit JSON `null`
  (`Some(None)`) and a value (`Some(Some(value))`). Existing constructors and
  comparisons need one more `Some`; when only the value matters, prefer
  `field.flatten()` (for example,
  `body.stream.flatten().unwrap_or(false)`). Required nullable properties
  remain `Option<T>`, but now serialize `None` as the required JSON `null`
  instead of omitting the key.
- Structs used as discriminated-union variants retain their discriminator
  fields. Constructing a variant payload directly must now initialize the tag
  field with its generated enum value. Parent unions use explicit
  discriminator-directed Serde dispatch instead of stripping the tag with an
  internally tagged derive.
- Correct schema information can change generated names and field types.
  Inline and nested types now use path/provenance-aware names; nullable
  containers and references keep their wrappers; scalar `allOf`, combined
  object/union compositions, constrained `additionalProperties`, and nested
  unions no longer fall back to incomplete carriers or `serde_json::Value`.
  Regenerate code and update imports, struct literals, and enum pattern matches
  rather than expecting the `0.14.x` model shape.
- Integer types are selected from the effective schema bounds and may widen
  (for example, from `i32` to `i64` or `u64`). With either typed date strategy,
  JSON Schema `format: time` now remains `String` because RFC 3339 full-time
  includes an offset that `chrono::NaiveTime` and `time::Time` cannot preserve.
  Binary model fields configured as `Vec<u8>` or `bytes::Bytes` still use those
  Rust types but now serialize as JSON strings instead of byte arrays.

#### Wire behavior

- `oneOf` deserialization now requires exactly one schema-valid object branch;
  ambiguous and no-match payloads are rejected. `anyOf` preserves the complete
  input object and chooses a schema-valid branch deterministically instead of
  silently dropping keys while trying variants. Applications that depended on
  the previous first-Serde-match behavior should handle the resulting decode
  errors explicitly.
- Discriminator mappings, `const`/`enum` tag domains, required tags, and
  multi-value tag domains are enforced. A mapped branch may fall back to
  structural matching only when the preferred branch does not validate, and a
  missing tag may fall back only where the branch schema permits it. Payloads
  previously accepted with contradictory, invented, or stripped tags can now
  be rejected.

#### Library API

- `openapi::Schema` gained `Bool(bool)`, and
  `openapi::SchemaDetails::{minimum, maximum}` changed from `Option<f64>` to
  `Option<serde_json::Number>` so wide integer bounds are not rounded.
- `analysis::SchemaType` gained `Nullable`; its `Union` and
  `DiscriminatedUnion` variants gained `exclusive`. `analysis::PropertyInfo`
  gained `synthesized_required`, while `analysis::UnionVariant` gained
  `discriminator_values`, `preferred_discriminator_values`,
  `discriminator_field_declared`, and `discriminator_field_required`.
  Downstream exhaustive matches and public-struct literals must include the
  new variants and fields.

### Added

- The 55-spec compile gate now generates deterministic JSON instances for
  representable component schemas, validates them against the source JSON
  Schema, hydrates and serializes the exact generated Rust models, validates
  their output, and requires a stable second round trip. Targeted runs such as
  `scripts/spec-compile.sh anthropic` use the same gate and report sample and
  skip coverage. The completed corpus run covered 28,139 of 29,045 components
  with 103,031 schema-valid samples and 906 explicit skips.
- The `internal-tools` feature now exposes the `schema-roundtrip` binary and
  module used by the corpus gate; the validation-only `uuid` dependency remains
  outside normal CLI and library builds.

### Changed

- Schema round-trip validation is enabled by default for non-parse-only
  `scripts/spec-compile.sh` runs. Set `SPEC_COMPILE_SCHEMA_ROUNDTRIP=0` only to
  isolate an unrelated generation or compile failure.

### Fixed

- Required nullable fields serialize `None` as explicit JSON `null` instead of
  omitting a key listed by the schema's `required` array. Nullable component
  schemas referenced by a property now propagate that nullability to the field.
- A composition nested as one branch of an outer `anyOf` is retained as a named
  Rust union variant instead of being silently dropped.
- Boolean subschemas (`true` and `false`) parse wherever JSON Schema 2020-12
  allows one — a property, a `$defs` entry, `not`, `if`/`then`/`else`,
  `contains`, `propertyNames`, `patternProperties`, `dependentSchemas`, a
  `oneOf` branch. `properties: {extra: true}` is how a spec says "this key
  exists, any value"; one of those anywhere in a document used to fail the whole
  thing with "data did not match any variant of untagged enum Schema" (#63).

  `true` generates `serde_json::Value` and `false` a value that cannot occur —
  both reported as faithful by `--report-untyped`. In a union, a `true` branch
  makes the union unconstrained and a `false` branch is dropped, so
  `oneOf: [A, false]` is `A`.
- Integer keywords written as decimals — `maxItems: 2.0`, which JSON Schema
  permits and the 2020-12 suite exercises — are read as the counts they are
  rather than rejecting the document. A fractional value like `2.5` is still an
  error.

  Together these take the vendored JSON Schema 2020-12 corpus from 38 parse
  failures to zero, with no round-trip loss.
- Nullable values are preserved through reference siblings, array items,
  additional-property values, multi-branch unions, `allOf`, and null-only enum
  schemas instead of being rejected or collapsed into a non-null type.
- Inline schemas use collision-safe provenance paths, and components are no
  longer overwritten by same-named inline types. Scalar and union carriers in
  `allOf` keep all declared information, including sibling object properties.
- Closed empty objects, constrained dynamic object keys, boolean literal field
  names, wide integer domains, binary strings, and RFC 3339 time offsets now
  round-trip without changing their schema-defined JSON shape.

## [0.14.0] - 2026-08-27

### Added

- `openapi-to-rust generate --report-untyped` reports every generated field that
  carries `serde_json::Value`, grouped by why, and marks each **faithful** (the
  schema declared an unconstrained value) or **recoverable** (the generator
  dropped type information the schema carried). `--json` emits the findings with
  paths for tooling.
- `scripts/untyped-census.sh` runs that across `specs/` and rewrites
  `tests/conformance/untyped-report.md`, so a change that alters which fields
  get typed shows its corpus delta in review; `--check` fails when the report is
  stale.
- Generated extensible enums now expose `as_str` and implement `Display` and
  `AsRef<str>`, matching what generated string enums already had. Needed because
  a multipart form field, query parameter, or header can now be one.

### Changed

- **Breaking (generated API).** Positional item schemas — 2020-12
  `prefixItems` and the draft-04 `items: [A, B]` spelling — now generate typed
  Rust tuples instead of `Vec<serde_json::Value>`, when the spec pins the
  array's length (`minItems`/`maxItems`, `items: false`, or
  `additionalItems: false`). A `[string, integer]` pair becomes
  `(String, i64)`; a `$ref` position keeps its named type, and an inline object
  position is hoisted to one. When no extras are allowed but the length varies
  and every position shares a type, the array becomes `Vec<T>`.

  An *open* `prefixItems` still generates `Vec<serde_json::Value>` on purpose:
  it permits extra elements of any type, and a fixed-arity tuple would reject
  payloads the spec allows (#62).

- **Breaking (library API).** `SchemaType` gained `Untyped { shape, reason }`,
  which replaces the stringly-typed `Primitive { rust_type: "serde_json::Value" }`
  fallbacks and carries why a value could not be typed, and `Tuple {
  element_types }` for fixed-length positional items. `SchemaType::Object`
  gained a `variant` field holding a union declared alongside its properties.
  Exhaustive matches and struct literals need updating.
- **Breaking (library API).** `Schema::OneOf` gained a `schema_type` field, so a
  union that also declares `type` keeps it; `Items` gained a `Bool` variant for
  2020-12 boolean schemas. `SchemaAnalysis::untyped_fields()` returns the
  census.

### Fixed

- Schemas that carried enough information to type no longer degrade to
  `serde_json::Value`. Across the 57-spec corpus this types every field the
  census could attribute to a dropped type — 3,347 of them — taking the total
  untyped surface from 13,226 fields to 8,829, all of which are schemas that
  genuinely declared an unconstrained value (#62, #65):
  - `anyOf: [$ref, {type: object, nullable: true}]` — how OData spells "that
    type, or null" — becomes `Option<T>` instead of an untyped union (2,127
    fields in Microsoft Graph alone);
  - an inline object, union, enum, or merged `allOf` in a field or element
    position is hoisted to a named type instead of being dropped by the
    generator, which could not render one inline;
  - `allOf` with a single member takes that member's type, and `allOf` inside
    array items is analyzed instead of ignored;
  - a `$ref` to any local JSON Pointer resolves — a parameter's schema, one
    member of another schema's composition — not only
    `#/components/schemas/<name>`;
  - `type: null` becomes `()`, which serde reads and writes as `null`;
  - a union whose branch list is empty takes the schema's declared type; a
    union of one branch is that branch; branches differing only in constraints
    share one type; branches that only alternate `required` describe the
    object their properties declare; and branches that are local pointers are
    expanded before the union is built;
  - a schema declaring `properties` *and* a union — "these fields, and one of
    these shapes" — generates the struct with the union in a
    `#[serde(flatten)]` field, instead of discarding both halves (#65).
- `items: false` and `items: true` — 2020-12 boolean schemas, and the canonical
  way to close a tuple — now parse instead of failing the document with "data
  did not match any variant of untagged enum Schema" (#62).

- Reference cycles that run through a synthesized type — a hoisted union, a
  hoisted property type — are detected, so the generated enum is boxed instead
  of having infinite size. Typing a field that was previously
  `serde_json::Value` can close a cycle the untyped value had been breaking by
  accident.

## [0.13.0] - 2026-08-26

### Changed

- **Breaking (library API).** `SchemaDetails.items` is now `Option<Items>`
  rather than `Option<Box<Schema>>`, so the keyword can hold either the
  2020-12 single-schema form or a draft-04 positional tuple. Read the former
  through `SchemaDetails::item_schema()` and the latter — unified with
  `prefixItems` — through `SchemaDetails::positional_items()`. Generated code
  is unaffected.
- **Breaking (library API).** `GeneratorError` gained a `ParseErrorAt`
  variant carrying the JSON Pointer of a located parse failure. Exhaustive
  matches over the enum need a new arm.

### Fixed

- The draft-04 positional tuple form `items: [A, B]` — still emitted under
  `openapi: "3.1.0"` by FastAPI/pydantic v1 — now parses instead of failing the
  whole document, generating what the 2020-12 spelling `prefixItems: [A, B]`
  generates. Generated Axum validators receive the canonical spelling, so the
  positions are actually checked at runtime (#60).
- Document parse failures now name the offending node by JSON Pointer, e.g.
  `Failed to parse OpenAPI spec at #/components/schemas/Body/properties/pair/items`,
  instead of reporting only "data did not match any variant of untagged enum
  Schema" with no way to find it in a large spec (#60).

## [0.12.3] - 2026-08-22

### Fixed

- OpenAPI 3.1 schemas with multiple non-null types now generate proper Rust
  unions instead of being treated as nullable versions of their first type;
  array and object members retain their declared shapes.

## [0.12.2] - 2026-08-18

### Fixed

- Schemas that pair `allOf` with a redundant sibling `type: object` are now
  parsed as compositions instead of plain typed objects, so the composed
  members are merged into the generated struct rather than dropped.

## [0.12.1] - 2026-08-07

### Fixed

- Distinct OpenAPI component keys that normalize to the same Rust identifier
  are deterministically disambiguated instead of silently dropping a model;
  references, discriminator mappings, dependencies, and operation schemas are
  rewritten to the emitted names.
- Implicit discriminators are selected only when every union branch has a
  unique constant value. Ambiguous unions now remain untagged, preserving
  nested constant fields so Serde can distinguish branches at runtime.

### Changed

- The real-world compile corpus now includes the OpenCode OpenAPI 3.1 document.

## [0.12.0] - 2026-07-29

This release broadens the set of real-world protocols that generated clients
and servers can represent, and replaces the old inline SSE helpers with a
reusable typed transport. Regenerated clients may have new request/response
types, a new `ApiError::raw_body` field, and newer HTTP dependencies; review
generated-code diffs when upgrading.

### Added

- SSE-enabled output now includes a standalone `sse.rs` transport with
  `SseClient`, raw `SseEvent<String>` streams, typed JSON `SseEvent<T>` streams,
  and the backwards-compatible payload-only stream. Event name, ID, and
  server-provided `retry:` delay remain available to callers.
- SSE streams can reconnect with bounded exponential backoff, honor the
  server's `retry:` value, and send the most recently observed event ID as
  `Last-Event-ID`. HTTP 429, 5xx, connection failures, and early EOF are
  retryable; invalid content types and other terminal errors are not. The
  generated runtime was exercised against live OpenAI- and
  Anthropic-compatible streaming endpoints.
- Flat `multipart/form-data` object schemas generate typed reqwest clients and
  Axum extractors, including required and optional binary/scalar fields,
  configured body limits, validation, and deterministic rejection of shapes
  the generator cannot encode symmetrically.
- Generated clients and servers support bounded binary and text request bodies,
  including `application/octet-stream`, `application/pdf`, `text/plain`, XML,
  and `application/jwt`. Non-JSON responses preserve exact bytes, and
  `ApiError<E>::raw_body` exposes the unmodified response alongside its lossy
  text rendering.
- Buffered client responses and SSE error responses have an 8 MiB default
  limit, configurable through `http_client.max_response_body_bytes` and the
  generated runtime builders. Oversized bodies return `ResponseTooLarge`
  without buffering beyond the limit.
- Component-level Request Body Object references are resolved during operation
  analysis, so `requestBody: { $ref: ... }` participates in normal client and
  server generation.
- The checked-in corpus now includes Storyden, and the documentation includes a
  dated Progenitor workflow comparison with a reproducible compile benchmark.

### Changed

- Generated HTTP dependencies now target `reqwest` 0.13,
  `reqwest-middleware` 0.5, `reqwest-retry` 0.9, `reqwest-tracing` 0.7, and
  `thiserror` 2. Required reqwest and middleware features are inferred from the
  selected operations, including query, form, multipart, streaming, and JSON
  usage; rustls builds use reqwest 0.13's `rustls` feature.
- AWS query-protocol operations can use bounded nested object/array form
  encodings, while simple array headers and path parameters with literal
  prefixes or suffixes now have matching typed client/server serialization.
- Text and binary response media produce `String` and `bytes::Bytes` values
  instead of being forced through JSON or lossy UTF-8 conversion. Generated
  server response variants retain their declared media type.
- The real-world corpus contains 56 documents: 55 supported OpenAPI specs and
  one intentionally skipped Swagger 2.0 Gitea document. The ordinary full tier
  compiles 54 and reports Microsoft Graph as generate-only because its generated
  crate exceeds CI memory; `SPEC_COMPILE_FORCE_CHECK=1` enables local
  compile-verification on larger machines.

### Fixed

- Bodyless operations that declare request-content semantics send
  `Content-Length: 0`; ordinary methods without content semantics remain
  unchanged, and optional bodies add the header only when absent.
- Media selection recognizes PDF as binary and XML, `+xml`, and JWT as text,
  prefers schema-bearing vendor JSON over schema-less canonical JSON, and
  rejects wildcard or proprietary request media instead of emitting an invalid
  `Content-Type`.
- Recursive annotation-only `allOf` references are aliases again, avoiding
  expansion overflows, and generated server code consistently uses canonical
  Rust model names while avoiding response-enum name collisions.
- Spec parsing tolerates literal tabs in YAML block-scalar prose and ignores
  extension scalars parked inside `paths`. AWS route fragments are stripped and
  synthetic webhook paths receive a leading slash.
- Server-side validation normalizes common Java POSIX, ECMA Unicode, and legacy
  octal regex syntax; unsupported look-around/backreference patterns no longer
  abort generation. Component keys that resemble JSON Schema keywords are
  namespaced in generated validation bundles.
- Portable scratch directories and complete generated dependency fragments
  keep the expanded corpus and packaged examples compiling on clean CI runners.

## [0.11.0] - 2026-07-27

Nearly everything here was found by generating a client from RunPod's published
OpenAPI document and exercising it against the live API. The spec was accurate;
the generator was not. Two of these defects broke real calls outright, and both
would have passed any amount of spec-diffing.

### Changed

- `format: float` now maps to `f64` instead of `f32`. JSON carries no binary32,
  so the declared format describes the server's storage rather than the
  transport: a value sent as `0.03` survives in `f64` but becomes
  `0.029999999329447746` through `f32`, which matters when the field is money.
  Set `float_precision = "f32"` under `[generator.types]` to map strictly by
  declared format. `--types-conservative` keeps the literal `f32` mapping.

### Fixed

- Parameter-level inline enums honor `x-enum-varnames`. Schema-level enums
  already did, so the same enum produced different Rust variant names depending
  on whether it lived in `components.schemas` or on a parameter. A varnames
  array whose length disagrees with `enum` is ignored rather than applied to a
  prefix.
- Properties that are both `required` and nullable via OpenAPI 3.1's
  `type: ["X", "null"]` now generate `Option<T>` instead of a bare `T`, in plain
  object schemas and in `allOf`-composed ones alike. Previously such a client
  compiled and then failed to deserialize the first real response containing
  `null`. All three nullability spellings (`nullable: true`, the 3.1 type array,
  and an `anyOf`/`oneOf` null branch) now route through one helper.
- Client operations whose only success content is `text/event-stream` return a
  `futures_util::Stream` of bytes instead of `()`. They previously buffered the
  response with `.text()`, which never returns on a live SSE stream and hung the
  caller's task indefinitely.
- Generated clients default `base_url` to the document's `servers[0].url` when
  configuration does not set one, so `HttpClient::new()` targets the real API
  instead of an empty string. Explicit configuration still wins; relative and
  templated server URLs are ignored.
- The `Default(..)` per-operation error variant is now constructed for responses
  matched by the spec's `default` response. It was previously declared but
  unreachable, so a typed `default` body still surfaced as `typed: None`.
- Specs with `multipart/form-data` operations now request reqwest's `multipart`
  feature in `REQUIRED_DEPS.toml`. The feature was enabled for
  `reqwest-middleware` but not for `reqwest` itself, so generated file-upload
  clients failed to compile.

### Internal

- The `full-spec-compile` CI tier passes again. It had been killed with SIGTERM
  roughly 25 minutes into a 240-minute budget, on `main` as well as branches.
  The cause was memory, not time or disk: `microsoft-graph` generates 2.4M lines
  from 16,153 operations and peaks at ~14.3 GB in a single rustc process against
  a 16 GB runner. It is now generated but not compile-checked, reported in its
  own bucket so a green run is never mistaken for full corpus verification.
  `SPEC_COMPILE_FORCE_CHECK=1` checks it where there is headroom.

## [0.10.0] - 2026-07-26

### Added

- Every-PR compatibility coverage for the generated Anthropic Messages server
  through the pinned official Python SDK, including unary and SSE responses.

### Changed

- Regenerated server response enums now use the declared status in bodyless and
  SSE variant names and require a runtime status for wildcard/default variants.
  This is a source-breaking correction for existing server trait implementations.

### Fixed

- Config-driven `server list` and `server add` now apply
  `generator.schema_extensions`, so overlay-provided operations and SSE media
  types match generation.
- Schema extensions accept the documented JSON, YAML, and YML formats with
  path-rich parse errors.
- Generated server response enums retain reusable Response Object references,
  including structurally compatible local refs stored outside
  `components.responses`, plus bodyless status codes, vendor/problem JSON media
  types, SSE status codes, and runtime status values for wildcard/default
  responses.
- Server generation rejects response sets that contain only unsupported media
  types and reports normalized Rust identifier collisions between distinct tags.
- Server example tests use Cargo's current integration-test binary instead of
  a potentially stale hard-coded `target/debug` executable.

## [0.9.1] - 2026-07-26

### Fixed

- Restored client generation for operations whose selected JSON or form request
  content declares no schema. These operations keep their historical no-body
  client signature, while server generation fails with an actionable error
  because there is no request contract to validate.

## [0.9.0] - 2026-07-26

### Added

- Default-on request validation for generated Axum servers, compiled offline
  from the selected OpenAPI/JSON Schema contract with bounded body and error
  limits.
- Sanitized `application/problem+json` responses for malformed input (`400`),
  oversized bodies (`413`), undeclared media types (`415`), schema violations
  (`422`), and generated contract mismatches (`500`).
- Typed validation for supported path, query, header, cookie, JSON, and
  form-urlencoded inputs, plus lazy `ApiError::problem_details()` decoding in
  generated clients without replacing documented typed errors.
- Live generated-client/server and independent-client compatibility tests that
  verify status codes, stable JSON Pointer locations, redaction, deterministic
  error caps, and handler isolation.

### Changed

- Generated servers and exact dependency fragments now target Axum 0.8 and its
  `{parameter}` route syntax consistently. Trait implementations use the direct
  `async-trait` dependency because Axum 0.8 no longer re-exports the attribute
  macro (#38).
- Server request constraints now use `jsonschema` 0.49 with remote file/HTTP
  resolution disabled. Model types remain free of validation derives.
- Unsupported aggregate parameter encodings and selected multipart, text, or
  octet-stream server bodies fail generation explicitly instead of being
  silently omitted.

### Fixed

- OpenAPI schema serialization now omits absent optional keywords while
  preserving an explicit `const: null`, preventing missing keywords from
  becoming unintended null constraints or otherwise disabling validation.
- Vendor JSON media types are retained end to end, and generated servers match
  the media type selected from the operation rather than accepting every
  `application/*+json` body.

## [0.8.0] - 2026-07-19

### Added

- An in-browser WASM playground at
  [openapi-to-rust.dev/playground](https://openapi-to-rust.dev/playground):
  paste a spec or fetch one by URL and get the exact generated file set —
  byte-identical to `openapi-to-rust generate <SOURCE>` — with a downloadable
  runnable crate.
- A default-on `cli` feature gating clap and reqwest. With
  `--no-default-features` the library compiles on `wasm32-unknown-unknown`;
  URL policy and spec parsing moved into the shared `spec_source` module.

### Fixed

- `ApiError` display output now bounds large response-body previews and includes
  typed error details or typed-body parse failures when available (#29).

## [0.7.0] - 2026-07-17

### Added

- Direct generation from a local OpenAPI document or bounded HTTPS URL:
  `openapi-to-rust generate <SOURCE>`.
- `openapi-to-rust init <SOURCE>`, plus deterministic `--dry-run`, `--check`,
  `--quiet`, and `--json` generation modes.
- Optional `[client].operations` selection and model pruning shared with the
  server operation scope.
- `Default` for all-optional request models, required-field constructors,
  fluent optional setters, and opt-in operation builders.
- A complete `REQUIRED_DEPS.toml` for the exact generated output.
- `base64_url_unpadded` as a spec-wide `format: byte` strategy for RFC 7515
  URL-safe, unpadded data.
- Contributor, support, security, conduct, issue-form, and pull-request
  scaffolding, plus a docs.rs library overview and compile-checked example.
- The public CLI as Cargo's default binary, so plain `cargo run -- ...` works
  even though feature-gated internal maintenance binaries are declared.

### Fixed

- Array items with an inline string enum now generate a named enum
  (`{Parent}Item`) instead of collapsing to `Vec<String>`, including
  `anyOf`-nullable arrays and typeless OpenAPI 3.1 enums (#33).
- README compatibility, corpus, and conformance claims; pull-request and
  scheduled full-corpus CI tiers; and release preflight checks.
- Canonical `[generator.types]` configuration parsing, strict unknown-field
  rejection, config-relative paths, and actionable migration errors.
- `cargo install --locked openapi-to-rust` packaging: only the public CLI is
  installed, packaged inputs are complete, and obsolete duplicate dependency
  versions were removed.
- Server query extraction now mirrors generated client serialization for typed
  form, repeated-array, comma-delimited, and deep-object query parameters.
- Generated client requests now support non-JSON bodies, optional bodies,
  typed headers, path encoding, and collision-safe operation signatures.

## [0.6.0] - 2026-07-13

### Added

- OpenAPI `style`/`explode`-aware client serialization for object and array
  query parameters, including form-exploded objects, comma-joined form values,
  deep-object parameters, and repeated arrays.
- Shared-target full-corpus compile tooling in `scripts/spec-compile.sh`.

### Changed

- Regenerated client signatures use typed objects and arrays instead of opaque
  `Option<impl AsRef<str>>` arguments for the supported query styles. This is a
  source-breaking correction for regenerated pre-1.0 clients.

## [0.5.3] - 2026-07-11

- Added working generated serde codecs for `time::Date` and `time::Time`.

## [0.5.2] - 2026-07-11

- Honored integer and number formats for query and path parameters.

## [0.5.1] - 2026-07-07

- Restricted the crates.io package to the source, manifest, README, and license.

## [0.5.0] - 2026-07-07

### Added

- Opt-in Axum server generation with operation selectors, per-tag traits,
  typed response enums, router factories, SSE response support, and model
  pruning.
- OpenAPI 3.1 modeling and experimental parsing for selected OpenAPI 3.2
  fields and methods.
- Typed scalar strategies, typed `additionalProperties`, operation-level typed
  errors, strict extension parsing, webhook ingestion, and SSE auto-detection.
- End-to-end OpenAI Responses and Anthropic Messages server examples.

### Fixed

- Numerous real-spec generation failures involving operation identifiers,
  signed enum values, recursive unions, parameter collisions, optional request
  bodies, range response codes, and path-segment encoding.

[Unreleased]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.26.0...HEAD
[0.26.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.25.0...v0.26.0
[0.25.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.24.0...v0.25.0
[0.20.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.19.0...v0.20.0
[0.19.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.18.0...v0.19.0
[0.18.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.17.0...v0.18.0
[0.17.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.16.0...v0.17.0
[0.16.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.12.3...v0.13.0
[0.12.3]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.12.2...v0.12.3
[0.12.2]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.12.1...v0.12.2
[0.12.1]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/gpu-cli/openapi-to-rust/releases/tag/v0.6.0
[0.5.3]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/gpu-cli/openapi-to-rust/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/gpu-cli/openapi-to-rust/tree/v0.5.0
