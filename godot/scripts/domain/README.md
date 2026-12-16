# Domain Layer

Place deterministic gameplay rules, value models, transactions and validation here.

- Prefer typed GDScript classes extending RefCounted or Resource when appropriate.
- Do not require a live scene tree for domain calculations.
- Do not derive outcomes from Node iteration order, physics callback order, wall-clock time or transient instance IDs.
- Use stable authored IDs for persistent identity.
- Keep random generation explicit and seedable where replay or deterministic outcomes require it. `DeterministicRng` ports the legacy SplitMix64 sequence; its signed GDScript integers carry u64 two's-complement bit patterns.
- Save data uses explicit DTOs, never direct Node/ECS serialization. `SaveDocument` is only the versioned envelope; feature-specific typed payload DTOs must validate before runtime restoration.
- `SaveStore` writes only under `user://`, stages and verifies a sibling temporary file, then replaces the destination by same-directory rename. Treat atomicity as filesystem-dependent, not as a universal power-loss guarantee.
- Encode unsigned 64-bit identifiers/counters as canonical 16-character lowercase hex strings with `Unsigned64Codec`; do not store them as JSON numbers.
- `SaveMigrator` applies explicit one-version steps to a deep-copied candidate. Missing, invalid, skipped and future migrations fail closed; callers commit the returned candidate only after all domain validation succeeds.
