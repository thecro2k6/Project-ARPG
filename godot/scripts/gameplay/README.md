# Gameplay Integration Layer

Contains Godot-facing actors and coordinators that connect domain rules to scenes, physics, animation and player input.

Keep scene ownership and engine integration here; keep reusable deterministic rules in `scripts/domain/`. Player target selection must never implicitly issue an attack.
