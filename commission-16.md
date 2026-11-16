<!-- [LAYER: UI] -->
YES. The engineer needs an implementation specification, not another conceptual architecture presentation.

I'm translating this into a proper engineering commission: concrete modules, data entities, application behavior, architectural boundaries, implementation order, and acceptance tests.

The key directive is that **the engineer must build a working enterprise business management application, not merely establish infrastructure for one.**

# ENGINEERING COMMISSION

## Unified Enterprise Business Operations Platform

**Commissioning Authority:** MAJO — Executive Office\
**Recipient:** Lead Software Engineer\
**Project Classification:** Full-Stack Enterprise Application\
**Directive:** Product Architecture, Implementation, and Functional Delivery

---

# 1. Project Objective

Design and implement a unified enterprise business operations platform that allows an organization to manage its commercial activities, customers, transactions, products, inventory, customer service, fulfillment, and internal operations through one integrated application.

The platform must combine the practical capabilities traditionally found in:

- Customer relationship management systems (CRM).
- Customer support and ticketing platforms.
- Ecommerce administration systems.
- Order management systems (OMS).
- Inventory management systems.
- Warehouse and fulfillment management systems.
- Financial transaction management systems.
- Business workflow and administration platforms.

These capabilities must operate as interconnected business domains within one application.

**This is a software implementation commission. It is not a request for a conceptual framework, philosophical research project, AI agent demonstration, or architecture-only deliverable.**

The engineer is expected to deliver working software with persistent data, functional interfaces, business logic, APIs, and automated tests.

# 2. Product Architecture

Build one application with five interconnected business domains.

## Domain A — Relationship Management

Responsible for maintaining the organization's relationships with customers, suppliers, employees, and business entities.

Required modules:

1. Customer management.
2. Supplier management.
3. Contact management.
4. Customer addresses.
5. Customer segmentation.
6. Customer account status.
7. Customer activity history.
8. Internal notes and attachments.

Customer records must be reusable throughout the application.

An order, ticket, payment, return, or shipment must reference the appropriate customer record rather than create independent customer identities.

## Domain B — Business Transactions

Responsible for managing commercial activity.

Required modules:

1. Product catalog.
2. Product categories.
3. Product variants and SKUs.
4. Pricing management.
5. Discounts and promotions.
6. Shopping cart or order creation.
7. Order management.
8. Order line items.
9. Payment management.
10. Refund management.
11. Invoice and transaction records.

The order management system must support:

- Order creation.
- Order editing where permitted.
- Order status transitions.
- Multiple line items.
- Quantity and price calculations.
- Taxes, shipping, discounts, and totals.
- Payment status.
- Order cancellation.
- Partial and full refunds.
- Order history.
- Customer association.

Orders must have a defined lifecycle and enforce valid state transitions.

## Domain C — Resource Management

Responsible for managing the resources required to conduct business.

Required modules:

1. Inventory management.
2. Stock levels.
3. Stock adjustments.
4. Inventory reservations.
5. Warehouse management.
6. Supplier associations.
7. Purchase orders.
8. Goods receiving.
9. Inventory transfers.
10. Fulfillment management.
11. Shipment management.
12. Carrier and tracking information.

Inventory must be quantity-aware and transactionally consistent.

The system must prevent concurrent order operations from silently overselling available inventory.

Inventory adjustments, reservations, releases, and receipts must be recorded as traceable operations.

## Domain D — Service Management

Responsible for managing customer service and post-purchase operations.

Required modules:

1. Ticket management.
2. Ticket queues.
3. Ticket assignment.
4. Ticket priorities.
5. Ticket statuses.
6. Conversation threads.
7. Internal notes.
8. Customer communication.
9. Attachments.
10. SLA management.
11. Escalations.
12. Macros and response templates.
13. Knowledge base.
14. Returns and exchanges.
15. Customer issue resolution.

Tickets must support conventional helpdesk functionality, including creation, assignment, replies, internal notes, status changes, escalation, filtering, and resolution.

A ticket must be capable of referencing customers, orders, payments, products, shipments, and returns.

The support system must be fully functional in its own right, not merely an interface for viewing ecommerce records.

## Domain E — Operational Management

Responsible for coordinating the work required to operate the business.

Required modules:

1. Staff accounts.
2. Teams and departments.
3. Roles and permissions.
4. Task management.
5. Work assignment.
6. Approval queues.
7. Business workflows.
8. Configurable business rules.
9. Notifications.
10. Audit logs.
11. System configuration.
12. Reporting and analytics.

Tasks and approvals must be capable of referencing business records such as orders, tickets, shipments, returns, and purchase orders.

# 3. Unified Application Experience

Implement a single application shell with shared navigation, identity, search, notifications, and interface conventions.

The initial navigation structure should include:

- Overview
- Customers
- Suppliers
- Customer Support
- Orders
- Products
- Inventory
- Warehouses
- Fulfillment
- Returns
- Payments & Refunds
- Tasks & Approvals
- Workflows
- Analytics
- Administration

The application must provide three consistent levels of interaction:

**Global workspace:** Organization-wide operational information, search, notifications, and assigned work.

**Domain workspace:** The functional environment for managing a particular business activity.

**Record workspace:** The detailed view of an individual customer, ticket, order, product, payment, shipment, or other business entity.

All record workspaces should share a consistent design system and interaction model.

# 4. Unified Business Record Architecture

Implement a shared record and relationship infrastructure without collapsing all business objects into one generic database entity.

Every domain must own its authoritative business records.

Required core entities include:

| Entity            | Responsibility                    |
| ----------------- | --------------------------------- |
| Organization      | Business account or tenant        |
| User              | Authenticated staff identity      |
| Team              | Organizational grouping           |
| Customer          | Customer identity                 |
| Supplier          | Supplier identity                 |
| Contact           | Contact information               |
| Address           | Shipping and billing addresses    |
| Product           | Catalog product                   |
| ProductVariant    | SKU and purchasable configuration |
| Category          | Product classification            |
| Price             | Product pricing                   |
| Order             | Commercial order                  |
| OrderItem         | Order line item                   |
| Payment           | Payment transaction               |
| Refund            | Refund transaction                |
| Invoice           | Financial document                |
| Warehouse         | Inventory location                |
| InventoryItem     | Stock record                      |
| InventoryMovement | Stock change                      |
| Reservation       | Allocated stock                   |
| PurchaseOrder     | Supplier purchase                 |
| Ticket            | Customer support case             |
| Conversation      | Communication thread              |
| Message           | Individual communication          |
| Shipment          | Fulfillment shipment              |
| Return            | Return request                    |
| Task              | Assigned operational work         |
| Approval          | Authorization request             |
| Workflow          | Business process definition       |
| ActivityEvent     | Recorded business event           |
| AuditRecord       | Traceable system change           |
| Attachment        | Stored document or file           |

Relationships must be explicitly modeled and queryable.

For example:

Customer → Orders → Order Items → Products

Customer → Tickets → Conversations → Messages

Order → Payments → Refunds

Order → Inventory Reservations → Warehouse

Order → Fulfillment → Shipment

Ticket → Order → Shipment → Return

These relationships must be available to the application's interfaces and business logic.

# 5. Shared Application Services

Implement reusable services rather than duplicating foundational functionality in each module.

Required shared services:

**Identity and authorization**

- Authentication.
- Session management.
- Role-based access control.
- Permission enforcement.
- Organization and team membership.

**Record infrastructure**

- Canonical record identifiers.
- Relationship resolution.
- Record retrieval.
- Record activity history.
- Attachment association.

**Search**

- Global search across permitted business records.
- Domain-specific filtering.
- Search result navigation.
- Permission-aware results.

**Event infrastructure**

- Business event recording.
- Domain event publication.
- Event consumers.
- Reliable event delivery.
- Event history.

**Workflow infrastructure**

- Configurable triggers.
- Conditional rules.
- Actions.
- Task creation.
- Approvals.
- Escalations.

**Communications**

- In-app notifications.
- Email integration points.
- Customer communication records.
- Notification preferences.

**Administration**

- Application configuration.
- User and team management.
- Permission management.
- Audit history.

# 6. Technical Architecture Requirements

Use a domain-oriented architecture with explicit ownership of business logic and data.

The preferred initial implementation is a **modular monolith** with clear internal boundaries.

Do not introduce microservices merely for architectural appearance.

Each domain must expose defined service interfaces and must not directly manipulate another domain's internal implementation.

Recommended structural organization:

```
application/
    frontend/
        shell/
        navigation/
        components/
        design-system/
        workspaces/

    backend/
        api/
        authentication/

        domains/
            relationships/
            commerce/
            catalog/
            inventory/
            procurement/
            support/
            fulfillment/
            finance/
            returns/
            operations/

        shared/
            records/
            relationships/
            events/
            workflows/
            notifications/
            search/
            attachments/
            audit/
            permissions/

    database/
        migrations/
        seeds/

    integrations/
        payments/
        shipping/
        email/

    tests/
        unit/
        integration/
        end-to-end/
```

This is a logical organizational proposal. Adapt it to the existing repository and technology stack where appropriate.

Technical requirements:

- Persistent relational storage for authoritative business records.
- Database transactions for critical commercial operations.
- Explicit domain schemas and foreign-key relationships.
- API validation and consistent error handling.
- Reliable event publication, preferably using a transactional outbox where required.
- Idempotent processing of retried operations.
- Secure authorization at API and business-service boundaries.
- Database migrations and reproducible seed data.
- Automated tests for critical business invariants.
- Documented API contracts.

External payment, shipping, and communications providers should be integrated through replaceable adapters.

Do not hard-code one provider into the business domain.

# 7. Critical Business Workflows

The platform must support complete operational workflows, not disconnected CRUD operations.

## Workflow A — Customer Order

1. Select or create a customer.
2. Select products and variants.
3. Validate prices and availability.
4. Calculate order totals.
5. Create the order.
6. Record payment authorization or payment status.
7. Reserve inventory.
8. Initiate fulfillment.
9. Create shipment records.
10. Update order status.
11. Record all relevant business events.

## Workflow B — Customer Support

1. Create a ticket.
2. Resolve the associated customer.
3. Assign the ticket to a user or team.
4. Record the conversation.
5. Associate relevant orders or transactions.
6. Apply priority and SLA rules.
7. Execute an authorized resolution.
8. Record the resolution.
9. Close the ticket.

## Workflow C — Return and Refund

1. Initiate a return request.
2. Associate it with the original order.
3. Validate return eligibility.
4. Obtain required approval.
5. Record returned merchandise.
6. Update inventory when appropriate.
7. Execute an authorized refund or exchange.
8. Update the original order's financial state.
9. Notify the customer.
10. Preserve the complete transaction history.

## Workflow D — Operational Exception

1. Detect an operational exception.
2. Create an associated work item.
3. Assign responsibility.
4. Present relevant business records.
5. Execute the permitted corrective action.
6. Verify the resulting state.
7. Close the work item.
8. Record the event and outcome.

# 8. Interface and Product Quality Requirements

The application must be designed as a production-oriented enterprise product.

Required interface capabilities:

- Responsive application shell.
- Consistent navigation.
- Professional dashboard.
- Searchable and filterable data tables.
- Sorting and pagination.
- Saved views where appropriate.
- Bulk record actions.
- Rich record-detail pages.
- Contextual related-record panels.
- Activity timelines.
- Status indicators.
- Forms with validation.
- Confirmation flows for consequential operations.
- Empty, loading, success, and error states.
- Permission-aware controls.
- Consistent typography, spacing, and visual language.

Avoid implementing every screen as a generic CRUD form.

Different business objects need interfaces appropriate to their operational purpose.

For example, a ticket requires a conversation-oriented workspace, while an order requires a transaction-oriented workspace and a warehouse record requires inventory-oriented controls.

# 9. Implementation Sequence

Build the product in deliberate, testable increments.

**Stage 1 — Application Foundation**

- Application shell.
- Authentication.
- Organization model.
- Users, teams, roles, and permissions.
- Database and migration infrastructure.
- Shared design system.
- Global navigation.
- Audit and activity foundations.

**Stage 2 — Core Business Records**

- Customers.
- Suppliers.
- Products.
- Categories and variants.
- Addresses.
- Record relationships.
- Universal search foundations.

**Stage 3 — Commerce and Order Management**

- Order creation.
- Order line items.
- Pricing and calculations.
- Payment records.
- Order lifecycle.
- Inventory reservations.
- Order detail workspace.

**Stage 4 — Customer Support**

- Ticket creation and management.
- Queues and assignments.
- Conversations and messages.
- Internal notes.
- SLA and escalation.
- Customer and order associations.
- Ticket detail workspace.

**Stage 5 — Inventory and Fulfillment**

- Warehouses.
- Inventory records.
- Stock movements.
- Purchase orders.
- Fulfillment.
- Shipments.
- Tracking.
- Returns and exchanges.

**Stage 6 — Operational Coordination**

- Tasks.
- Approvals.
- Workflow engine.
- Notifications.
- Cross-domain business events.
- Configurable automation.

**Stage 7 — Reporting and Intelligence**

- Business dashboards.
- Operational reporting.
- Cross-domain analytics.
- Exception detection.
- AI-assisted operational capabilities.

Each stage must leave behind functional, testable software.

# 10. Acceptance Criteria

The commission is not satisfied by producing diagrams, documentation, mockups, placeholder screens, or disconnected CRUD implementations.

The following must be demonstrably functional.

### Application

- Users can authenticate and access the application.
- Roles and permissions control access.
- Navigation provides access to all implemented domains.
- Records can be searched and opened.

### Customer Management

- Customers can be created, edited, searched, and viewed.
- Customer records display associated orders and tickets.
- Customer history is preserved.

### Commerce

- Products and variants can be managed.
- Orders can be created and viewed.
- Order items and totals calculate correctly.
- Order statuses follow defined transitions.
- Payment records are associated with orders.

### Support

- Tickets can be created, assigned, updated, and closed.
- Conversations and internal notes persist.
- Tickets can reference customers and orders.
- Ticket history is preserved.

### Inventory and Fulfillment

- Inventory levels can be queried and adjusted.
- Reservations and releases are recorded.
- Fulfillment records can be created.
- Shipments can be associated with orders.
- Stock operations remain consistent under concurrent requests.

### Cross-Domain Integration

- Customer records are shared across support and commerce.
- Tickets can reference orders.
- Refunds update the appropriate financial records.
- Returns can affect inventory.
- Business events are traceable.
- Operational history remains available across related records.

### Quality

- Critical business logic has automated tests.
- API authorization is tested.
- Invalid business transitions are rejected.
- Database migrations can reproduce the schema.
- Errors are handled without silently corrupting business records.

# 11. Explicit Non-Goals

Do not substitute any of the following for the commissioned product:

- A philosophical organizational intelligence framework.
- An AI chatbot with enterprise branding.
- A generic agent orchestration platform.
- A ticketing-only application.
- A superficial ecommerce dashboard.
- A collection of unrelated CRUD pages.
- A static frontend populated with fabricated records.
- An architecture document without working implementation.
- A microservice demonstration without actual business functionality.

AI and organizational intelligence are future capabilities built on top of the operational system.

They are not substitutes for the operational system itself.

# 12. Final Engineering Directive

The engineer is authorized to make the technical decisions necessary to implement this product, subject to the requirements and acceptance criteria above.

Begin by inspecting the existing repository, identifying reusable infrastructure, and mapping the current implementation against this specification.

Preserve working functionality. Do not unnecessarily rewrite existing systems.

Produce an implementation plan that identifies:

- Existing capabilities.
- Missing capabilities.
- Required schema changes.
- Required application modules.
- Dependency ordering.
- Concrete implementation milestones.

Then begin implementation.

The primary objective is to deliver one cohesive, functional enterprise business operations platform in which customers, products, orders, payments, inventory, support cases, fulfillment, and organizational work are connected through shared business records and operational infrastructure.

**Success means an organization can actually run meaningful parts of its business through this application.**

The architecture exists to serve the product. The product is the deliverable.

## **MAJO's engineering interpretation**

There are three things I particularly want the engineer to understand:

1. **This is a product commission, not an architecture research commission.** The deliverable is functioning software.
2. **Unification happens at the data, business logic, workflow, and interface levels.** A shared login and sidebar do not make separate applications unified.
3. **The business domains retain their own rules and authoritative records.** Integration must not mean turning everything into one generic record type.

And I would hold the engineer to one concrete demonstration: create a customer, place an order, reserve inventory, process fulfillment, open a support ticket against that order, issue a refund, and verify that every related record reflects the resulting business state.

If that entire journey works coherently, we're finally building the product we commissioned.