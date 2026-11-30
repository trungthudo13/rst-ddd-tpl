# REST Handlers

Applies to this directory and child modules. Follow the [HTTP rules](../AGENTS.md).

- Receive requests, validate request format through extractors and mappers,
  invoke the injected application use case, and return mapped HTTP responses.
  Delegate conversions to `api/mappers/`. Business rules and state transitions
  belong to domain; orchestration and transaction boundaries belong to application.
- Every `#[utoipa::path(...)]` annotation declares an explicit tag matching its
  business namespace: operations under `handlers/item/` use `tag = "item"`;
  `handlers/health.rs` uses `tag = "health"`.
- Declare a nonempty English operation `description` of at most 200 characters.
  Response descriptions do not replace the operation description.
- Keep method, relative path, parameters, request body, responses, tag, and
  description consistent with the actual endpoint. The host owns prefixes,
  OpenAPI document assembly, and Swagger UI registration.
- Keep Rust files free of comments and bind struct arguments to local variables.
  Run the workspace checks, including `cargo lint`.
