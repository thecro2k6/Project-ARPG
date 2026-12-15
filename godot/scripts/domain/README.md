# Domain Layer

Place deterministic gameplay rules, value models, transactions and validation here.

- Prefer typed GDScript classes extending RefCounted or Resource when appropriate.
- Do not require a live scene tree for domain calculations.
- Do not derive outcomes from Node iteration order, physics callback order, wall-clock time or transient instance IDs.
- Use stable authored IDs for persistent identity.
- Keep random generation explicit and seedable where replay or deterministic outcomes require it. `DeterministicRng` ports the legacy SplitMix64 sequence; its signed GDScript integers carry u64 two's-complement bit patterns.
