<!-- [LAYER: UI] -->
Alright. This is the commission. We're moving from architectural investigation to engineering execution. The central instruction is that the engineer must produce an actual enterprise business operations platform—not another philosophical framework, abstract agent architecture, or collection of disconnected mock interfaces.

The systemic integrity work is part of the engineering requirements, not a substitute for building the product.

# ENGINEERING COMMISSION

## HEAV3NS — Unified Commerce & Business Operations Platform

**Commission Type:** Enterprise Platform Architecture and Engineering\
**Priority:** High\
**Objective:** Establish a production-oriented foundation for a unified enterprise commerce and customer operations platform.

---

## 1. Mission

Engineer a unified enterprise business operations platform that brings together customer-facing commerce, internal business administration, order management, inventory, payments, fulfillment, customer support, and organizational workflows.

The platform must support both sides of the business:

1. **Customer Experience:** Customers discover products, manage carts, complete purchases, access accounts, track orders, request returns, and interact with support.
2. **Business Operations:** Staff manage customers, products, pricing, orders, payments, inventory, warehouses, fulfillment, returns, support cases, staff permissions, workflows, and reporting.

These must operate as parts of one coherent business system.

This is not a ticketing application with ecommerce features bolted onto it. It is not an ecommerce storefront with a basic administration panel. It is a unified operational platform with shared business records, domain ownership, permissions, workflows, and commercial integrity.

The system must be designed around the actual lifecycle of a commercial transaction, from product configuration through purchase, payment, fulfillment, customer support, returns, and financial reconciliation.

## 2. Product Scope

### A. Customer-facing commerce

Implement the customer-facing application with:

- Storefront and product discovery.
- Product categories and search.
- Product detail pages and variant selection.
- Product availability and pricing.
- Shopping cart persistence.
- Guest and authenticated checkout.
- Address and shipping selection.
- Promotion and discount application.
- Payment processing integration boundaries.
- Purchase confirmation.
- Customer registration and authentication.
- Customer profile and address management.
- My Account.
- My Orders and order detail views.
- Shipment tracking.
- Cancellation requests.
- Return and exchange requests.
- Refund visibility.
- Customer support access.
- Order history and reorder functionality.

The customer experience must reflect authoritative business state. Do not invent or independently maintain order, payment, inventory, or fulfillment truth in the frontend.

### B. Internal business administration

Implement an operational administration interface with the following functional areas:

**Customer Management**

- Customer profiles and account history.
- Customer contact information.
- Customer-to-order relationships.
- Customer support history.
- Account status and administrative actions.

**Catalog Management**

- Product creation and editing.
- Product variants and attributes.
- Categories and collections.
- Product media.
- SKU management.
- Product availability.
- Product lifecycle and publication status.

**Pricing and Promotions**

- Base pricing.
- Variant pricing.
- Discount configuration.
- Promotion rules.
- Coupon management.
- Promotion eligibility and validation.
- Effective dates and expiration.
- Administrative preview and validation.

**Order Management**

- Order search and filtering.
- Order detail and line-item inspection.
- Payment status.
- Fulfillment status.
- Shipment information.
- Cancellation workflows.
- Return and exchange workflows.
- Refund processing.
- Order notes and operational history.
- Administrative intervention with auditable actions.

**Payment and Financial Operations**

- Payment attempts.
- Authorizations and captures.
- Refunds and partial refunds.
- Payment allocation.
- Payment-provider references.
- Failed and ambiguous transactions.
- Financial reconciliation.
- Transaction history.

**Inventory and Warehouse Operations**

- Inventory by SKU and location.
- On-hand inventory.
- Reserved inventory.
- Available-to-promise inventory.
- Inventory adjustments.
- Stock transfers.
- Warehouse allocation.
- Reservation expiration.
- Fulfillment allocation.
- Inventory discrepancy management.

**Fulfillment and Shipping**

- Fulfillment requests.
- Pick, pack, and dispatch workflows.
- Partial fulfillment.
- Multiple shipments per order.
- Carrier integration boundaries.
- Tracking events.
- Delivery confirmation.
- Failed delivery handling.

**Returns and Refunds**

- Return authorization.
- Return receipt.
- Inspection and disposition.
- Restock or write-off.
- Exchange processing.
- Partial returns.
- Refund allocation and settlement.
- Return exceptions.

**Customer Support**

- Ticket and conversation management.
- Customer and order context.
- Assignment and ownership.
- Queues and teams.
- Priority and severity.
- SLA tracking.
- Internal notes.
- Customer communication.
- Escalation and resolution.
- Links between support cases and commercial records.

**Organizational Administration**

- Staff accounts.
- Teams and departments.
- Roles and permissions.
- Administrative scopes.
- Approval workflows.
- Audit history.
- Business configuration.

**Reporting and Operations**

- Order and revenue reporting.
- Payment and refund reporting.
- Inventory reporting.
- Fulfillment performance.
- Support workload and SLA reporting.
- Exception queues.
- Operational dashboards.

These are actual business capabilities. They must have coherent data models, working application workflows, and backend behavior—not merely navigation entries or placeholder screens.

## 3. Architectural Requirements

### A. Unified business domain architecture

Establish explicit ownership of authoritative records.

At minimum, define the boundaries and responsibilities of:

- Identity and Access.
- Customer Management.
- Product Catalog.
- Pricing and Promotions.
- Cart.
- Checkout.
- Orders.
- Payments and Financial Records.
- Inventory.
- Warehouse and Fulfillment.
- Shipping.
- Returns and Refunds.
- Customer Support.
- Notifications.
- Workflow and Approvals.
- Reporting and Search.
- Audit and Exception Management.

Each domain must own its business rules and authoritative state.

Do not permit unrelated modules to independently modify another domain's authoritative records. Cross-domain operations must use explicit commands, events, and defined contracts.

A modular monolith is an acceptable starting architecture. Do not introduce distributed services without a concrete operational justification.

### B. Shared application foundation

Establish:

- A consistent application shell.
- Shared authentication and authorization.
- Tenant and organizational boundaries.
- Common navigation and administration patterns.
- Shared search capabilities.
- Shared notification infrastructure.
- Shared audit infrastructure.
- Consistent API and error conventions.
- Common entity relationships.
- Consistent operational status presentation.

The storefront and administration interface must use the same underlying business records.

### C. Data integrity and temporal history

The data model must support real commercial complexity.

Do not assume:

- One payment per order.
- One shipment per order.
- One refund per order.
- One return per order.
- One address for a customer.
- One price for a product.
- One fulfillment location.
- One status that describes every aspect of an order.

Support partial shipments, multiple payment attempts, partial refunds, partial returns, multiple fulfillment locations, and historical price and product snapshots.

Preserve the distinction between current records and the historical facts that existed when a transaction was committed.

Store sufficient provenance to establish where important records originated, when they changed, and which operation or policy produced a decision.

## 4. Systemic Integrity Requirements

The following requirements are mandatory architectural concerns, not optional future enhancements.

### A. Commercial integrity

A completed purchase must preserve a consistent commercial record of:

- Purchased products and variants.
- Quantities.
- Unit prices.
- Discounts.
- Taxes.
- Shipping charges.
- Currency.
- Customer and delivery information.
- Applicable policy versions.
- Final purchase totals.

Historical purchase records must not silently change when the current catalog, pricing, customer profile, or promotion configuration changes.

### B. Financial integrity

Payment processing and financial truth must be separate concepts.

Implement durable transaction records for:

- Payment attempts.
- Authorizations.
- Captures.
- Voids.
- Refunds.
- Partial refunds.
- Payment allocations.
- Provider references.
- Settlement and reconciliation status.

An ambiguous payment-provider response must not trigger an uncontrolled second charge.

A refund must be traceable to the relevant payment and order allocation.

Never represent an order as financially settled merely because an API request was accepted.

### C. Inventory integrity

Inventory must be represented through explicit quantities and movements.

Distinguish:

- On-hand.
- Reserved.
- Committed.
- Available.
- Damaged.
- Quarantined.
- In transit.

Prevent overselling through atomic allocation and reservation controls.

Inventory adjustments must be auditable. Reservation expiration and recovery must be deterministic.

### D. Transaction integrity

Every operation with financial, inventory, or fulfillment consequences must have defined retry and concurrency behavior.

Implement:

- Idempotency.
- Optimistic concurrency or equivalent conflict controls.
- Atomic state transitions where possible.
- Unique operation identifiers.
- Durable workflow records.
- Explicit timeout handling.
- Retry policies.
- Compensation handling.
- Reconciliation for uncertain outcomes.

A database transaction must not be mistaken for an atomic transaction across external providers and business systems.

### E. Event integrity

For asynchronous operations, account for:

- Duplicate events.
- Delayed events.
- Out-of-order events.
- Missing events.
- Failed consumers.
- Schema evolution.
- Replay and recovery.

Use durable event publication and idempotent consumption.

Rebuilding projections must never repeat external side effects such as charging a customer, issuing a refund, dispatching a shipment, or sending a transactional notification.

### F. Policy integrity

Centralize and version business policies governing:

- Pricing.
- Promotions.
- Tax.
- Shipping.
- Inventory allocation.
- Cancellation.
- Returns.
- Refunds.
- Payment eligibility.
- Support escalation.

Business decisions must be reproducible from their input context and applicable policy version.

Do not scatter contradictory implementations of the same business rule across frontend and backend modules.

### G. Identity, permissions, and isolation

Implement explicit authorization at the API and data-access boundaries.

Protect against:

- Unauthorized customer record access.
- Cross-tenant data exposure.
- Privilege escalation.
- Unauthorized financial operations.
- Unauthorized administrative changes.
- Insecure direct object references.
- Improper access to exports and attachments.

Customer identity, staff identity, organization membership, and commercial ownership must be modeled distinctly.

### H. Exception management

A failed business operation must become visible operational work.

Implement a durable exception model containing:

- Exception identifier.
- Affected business entity.
- Failure category.
- Severity.
- Detection time.
- Attempt history.
- Current owner.
- Required next action.
- Dependencies.
- Resolution status.
- Supporting evidence.

Provide an operational interface for investigating, assigning, escalating, and resolving exceptions.

Do not make critical business failures discoverable only through application logs.

## 5. Required Lifecycle State Machines

Define explicit state machines and permitted transitions for:

1. Cart.
2. Checkout.
3. Payment.
4. Order.
5. Inventory reservation.
6. Fulfillment.
7. Shipment.
8. Return.
9. Refund.
10. Support case.

Each state machine must specify:

- Valid states.
- Permitted transitions.
- Transition conditions.
- Responsible domain.
- Triggering commands or events.
- Retry behavior.
- Failure outcomes.
- Recovery behavior.
- Audit requirements.

Do not collapse independent lifecycles into a single generic status field.

For example, an order may be fulfilled while a refund remains pending, or partially shipped while another line item is awaiting allocation.

## 6. Adversarial Engineering Scenarios

Build and test the system against compound failure scenarios, not just happy-path CRUD operations.

At minimum, implement reproducible tests for:

**Scenario 1 — Duplicate payment**\
A customer submits checkout. The provider processes payment, but the response times out. The customer retries.

Expected result: one commercial purchase, no duplicate charge, and a reconciled payment outcome.

**Scenario 2 — Inventory contention**\
Two customers attempt to purchase the last available unit simultaneously.

Expected result: no overselling, deterministic allocation, and accurate customer-facing outcomes.

**Scenario 3 — Delayed payment confirmation**\
A payment provider sends a successful webhook after checkout has timed out or the customer has retried.

Expected result: correct reconciliation without creating duplicate orders or charges.

**Scenario 4 — Partial fulfillment**\
An order contains multiple items, but only some can be shipped.

Expected result: independent fulfillment and shipment records, accurate customer visibility, and correct remaining inventory.

**Scenario 5 — Partial return**\
A customer returns selected items from a multi-item order containing discounts.

Expected result: correct return authorization, item-level accounting, discount allocation, and refund calculation.

**Scenario 6 — Concurrent cancellation**\
A customer requests cancellation while a warehouse begins fulfillment.

Expected result: explicit concurrency resolution, no contradictory final state, and traceable operational handling.

**Scenario 7 — Contradictory external events**\
A carrier reports delivery while an earlier tracking event indicates a shipment exception.

Expected result: preserve evidence, resolve the authoritative state, and surface an exception when necessary.

**Scenario 8 — Administrative intervention**\
A staff member changes an order, issues a refund, or adjusts inventory while an automated workflow is operating.

Expected result: authorization, concurrency protection, audit history, and deterministic resolution.

**Scenario 9 — Event replay**\
A consumer receives the same financial or fulfillment event multiple times.

Expected result: safe processing without repeating irreversible side effects.

**Scenario 10 — Recovery after outage**\
The platform restarts after an outage while payment, inventory, and fulfillment operations have uncertain outcomes.

Expected result: durable workflow recovery, reconciliation, and no duplicate business operations.

## 7. Technical Deliverables

The engineer must produce a working, inspectable engineering result.

Required deliverables:

1. **Architecture**
   - System architecture diagram.
   - Domain ownership diagram.
   - Application and backend boundaries.
   - Data ownership and relationship model.
   - Event and integration architecture.
2. **Data**
   - Canonical domain schemas.
   - Database migrations.
   - Referential integrity.
   - Historical snapshot strategy.
   - Audit and exception records.
3. **Backend**
   - Working domain services or modules.
   - Defined APIs and contracts.
   - Validated business rules.
   - Explicit state transitions.
   - Transaction and recovery handling.
4. **Frontend**
   - Working customer-facing commerce application.
   - Working internal administration application.
   - Functional workflows connected to backend records.
   - Meaningful loading, validation, empty, error, and recovery states.
5. **Integrations**
   - Explicit provider boundaries.
   - Webhook verification.
   - Retry and idempotency handling.
   - Provider failure simulation.
   - Integration test harnesses.
6. **Testing**
   - Unit tests.
   - Domain integration tests.
   - API contract tests.
   - State-machine tests.
   - Concurrency tests.
   - Adversarial scenario tests.
   - Recovery and reconciliation tests.
7. **Operations**
   - Structured logs.
   - Correlation identifiers.
   - Business-level metrics.
   - Exception queues.
   - Health and readiness checks.
   - Backup and recovery documentation.
8. **Documentation**
   - Setup and deployment instructions.
   - Domain ownership and responsibilities.
   - API contracts.
   - State-machine definitions.
   - Operational procedures.
   - Known limitations and unresolved decisions.

## 8. Engineering Execution Strategy

Work in controlled, demonstrable increments.

**Phase 1 — Foundation**

- Establish application structure.
- Establish identity, permissions, and organizational boundaries.
- Establish domain ownership.
- Establish database and migration conventions.
- Establish audit, events, and exception infrastructure.

**Phase 2 — Commercial Core**

- Catalog.
- Pricing.
- Cart.
- Checkout.
- Orders.
- Payment records.
- Inventory and reservations.

**Phase 3 — Operational Core**

- Warehouse and fulfillment.
- Shipping.
- Returns and refunds.
- Customer support.
- Staff workflows and administration.

**Phase 4 — Customer and Staff Experience**

- Complete customer storefront and account workflows.
- Complete operational administration workflows.
- Connect customer and staff experiences to shared authoritative records.

**Phase 5 — Integrity and Recovery**

- Execute adversarial scenarios.
- Verify financial and inventory conservation.
- Verify idempotency and concurrency behavior.
- Verify event replay and recovery.
- Verify tenant and permission isolation.
- Verify operational exception handling.

Each phase must result in functioning, demonstrable capabilities. Do not build a large collection of disconnected interfaces and defer the underlying business logic.

## 9. Acceptance Criteria

The commission is successful when the platform demonstrates the following:

- A customer can discover a product, add it to a cart, complete checkout, and access the resulting order.
- Staff can manage the product catalog, pricing, customers, orders, and inventory.
- An order can move through payment, fulfillment, shipment, and delivery.
- A customer can request a return and receive a correctly allocated refund.
- Support staff can inspect customer and order context and manage a support case.
- Administrative actions are authorized and auditable.
- Financial and inventory operations are protected against duplicate execution.
- Partial fulfillment, partial returns, and partial refunds are supported.
- External integration failures produce recoverable operational states.
- Critical exceptions are visible and actionable.
- Customer-facing and administrative views remain coherent with authoritative business records.
- The adversarial scenarios above pass their defined acceptance tests.

## 10. Engineering Boundaries

The following are explicit instructions:

- Do not replace the product with a philosophy document.
- Do not build an agent framework in place of business functionality.
- Do not deliver a generic ticketing system and call it enterprise operations.
- Do not deliver an ecommerce template with superficial administration.
- Do not create disconnected mock modules.
- Do not duplicate authoritative business records across domains.
- Do not hide unfinished functionality behind placeholder buttons.
- Do not introduce unnecessary microservices or infrastructure complexity.
- Do not implement speculative future capabilities before the core commercial lifecycle works.
- Do not turn every conceivable future enhancement into a release blocker.

Use established engineering conventions, justify consequential architectural decisions, and prioritize working business functionality.

## 11. Release Governance

Separate findings into three categories:

**Release Blockers**\
Failures that violate commercial, financial, inventory, security, data ownership, or recovery invariants within the agreed scope.

**Required Before Completion**\
Capabilities explicitly included in this commission that remain incomplete or insufficiently demonstrated.

**Future Hardening**\
Improvements that are valuable but do not invalidate the agreed scope or prevent a successful release.

Do not silently expand acceptance criteria. Do not classify every possible future edge case as a release blocker.

The engineer must report completed functionality, test evidence, outstanding blockers, and future recommendations separately.

## 12. Final Directive

Build the actual business platform.

The central engineering challenge is not producing a storefront, a ticketing interface, or an administration dashboard independently. It is ensuring that all of them operate against one coherent commercial and operational reality.

A customer purchase must remain coherent across the cart, checkout, order, payment, inventory, warehouse, shipment, return, refund, support, and reporting domains.

The system must preserve that coherence under concurrency, external failures, retries, delayed events, administrative intervention, and recovery.

**The product is the complete business lifecycle. The interfaces are how customers and employees operate it.**

Deliver working software, explicit architecture, demonstrable integrity, and evidence of correctness.

That is the commission I'd put in front of the engineer. It gives them a real product to build, establishes the integrity constraints that distinguish it from another generic commerce platform, and defines a finite acceptance boundary. We are not commissioning an endless architectural audit. We're commissioning a working business system.