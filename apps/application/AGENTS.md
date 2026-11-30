# Application Layer

Applies to `apps/application/`.

## Responsibility and rationale

Execute use cases, orchestrate domain objects, manage transaction boundaries,
and coordinate dependencies through shared ports. Return domain entities or
explicit application results. Keeping orchestration here lets REST and future
inbound adapters reuse the same behavior without knowing a database or provider.

Define which operations must commit or roll back together. When a use case needs
atomic work across multiple writes, coordinate it through a shared port whose
implementation belongs to infrastructure. Keep database transaction APIs in
infrastructure; separate repository calls do not automatically share a transaction.

## Commands and queries

- Each operation has one input and handler in the same file under `commands/` or
  `queries/`. The Item example includes create, update, delete, bulk-delete, get,
  and list operations.
- Name inputs for intent, such as `CreateItemCommand` and `GetItemQuery`. They are
  application inputs, not transport DTOs, and must not derive wire serialization.
- Handlers are named `<Verb><Entity>Handler`, receive dependencies through their
  constructors, and expose `execute` as the public use-case entry point.
- Query handlers do not change state. Commands may return an entity or a clearly
  named application result.
- Keep entity invariants in the domain; invoke entity behavior rather than
  rebuilding or directly changing protected state in application code.
- Do not call one handler from another, create an all-purpose `ItemService`, or
  introduce base handlers, a generic use-case framework, or a `services/` module.
- Extract a helper or port only when real usage requires it. Shared helpers need
  at least two actual consumers. A large workflow may use smaller files while
  preserving its `execute` entry point.
- Add input fields because the use case needs them, not because an adapter does.

## Dependencies and outbound ports

- Runtime dependencies are domain/shared and ordinary value libraries only.
- Never import infrastructure, presentation, Axum, HiQLite, SQL, or a
  provider SDK. Do not construct concrete databases, brokers, or clients.
- Infrastructure interfaces for repositories, email, messaging, cache, service
  calls, or clocks belong in `shared/ports/`. Application defines the workflow
  requirements and consumes those contracts, not concrete adapters.
- Ports use provider-independent values and associated types or generic
  parameters for domain data; shared must not import domain/application.
- Bind `ItemRepository::Entity` to `domain::Item`. Handlers accept an injected
  `Arc<R>` where `R: ItemRepository<Entity = Item> + ?Sized`, supporting both a
  concrete implementation and `Arc<dyn ItemRepository<Entity = Item>>`.
- The default repository type is the trait object. Presentation can consume
  `CreateItemHandler`, `GetItemsHandler`, and the other handler types without
  importing infrastructure ports or choosing a provider.
- Do not resolve dependencies through a global service locator or instantiate
  providers inside use cases; the composition root supplies dependencies.
- Do not send messages or notifications directly through a provider.
- Propagate domain and port failures as `shared::Error` without layer wrappers.
  Missing writes remain `Error::NotFound`; unexpected failures stay distinct.
- Keep `ItemRow`, REST DTOs, HTTP statuses, endpoints, and credentials outside
  this package.

## Mappers

- Create explicit capability-specific mappers under `src/mappers/` for
  command/query ↔ entity and command/query ↔ domain business-model conversions.
  Implement the reverse direction with explicit context for any missing fields.
- Handlers must call mappers instead of assembling domain inputs, entities, or
  application outputs inline. Keep conversion implementations in mapper modules.
- Mappers perform structural conversion only. Domain behavior owns all business
  processing and validation; mappings must preserve protected entity construction
  and invariants.
- Transport schema ↔ command/query mappings belong in presentation. Application
  mappers must not import REST or persistence schema types.
- Required boundary mappers may have one consumer; other shared helpers still
  require the actual reuse specified above. Test both mapping directions and
  conversion failures.

## Definition of done

Each operation has a handler and a meaningful test with an in-memory repository
or test double. Tests require neither a live database nor a transport server.
Verify validation, state preservation, missing resources, and port failures as
appropriate. Keep module declarations in `<module>.rs`, tests in `src/tests/`, and
run the workspace checks in `apps/AGENTS.md`.
