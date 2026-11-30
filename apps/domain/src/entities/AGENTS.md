# Domain Objects

Applies to `apps/domain/src/entities/`. Follow the
[domain layer rules](../../AGENTS.md).

Store domain objects here, including their state and identity. These objects
enforce business rules, invariants, and state transitions. Keep fields private
and expose public getters, validated constructors, and methods that preserve
valid state. A rejected transition must leave the object unchanged.
