# Application Layer

Owns startup, scene transitions and cross-system orchestration. Keep services cohesive. Do not turn this directory into a global manager for unrelated gameplay state.

Autoloads are not preconfigured. Add one only when a genuinely application-wide service requires it and document its lifetime and ownership.
