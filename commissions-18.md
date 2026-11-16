<!-- [LAYER: UI] -->
MAJO commission: this is the next engineering pass for the unified business platform. The assignment is to establish **Product Domain Integrity** as a properly engineered subsystem, with enforceable contracts connecting catalog administration, product pages, product discovery, recommendations, URLs, offers, and cart/checkout.

The engineer is not being asked to produce another conceptual architecture document. The deliverable is an implemented, testable product domain whose components agree on the same product identity, publication state, purchasable offer, and customer-facing truth.

# ENGINEERING COMMISSION

## Product Domain Integrity — Contract Formalization & Implementation Pass

**Commissioning authority:** Executive Engineering\
**Assignment:** Product Domain Integrity\
**Priority:** Core platform infrastructure\
**Objective:** Eliminate systemic inconsistencies across product identity, catalog management, product detail pages, product suggestions, product URLs/slugs, pricing, availability, and purchase continuity.

---

## 1. Mission

Engineer a coherent Product Domain that serves as the authoritative foundation for product administration and customer-facing commerce.

The system must ensure that:

- A product has one stable identity across the platform.
- Product variants and sellable inventory items are represented correctly.
- Publication status determines where and how products may appear.
- Product URLs remain reliable through renames, migrations, and catalog changes.
- Product pages display accurate product, variant, price, and availability information.
- Search, categories, and recommendations cannot surface invalid or ineligible products.
- Cart and checkout revalidate the same commercial offer presented to the customer.
- Administrative changes propagate consistently without corrupting existing customer activity or historical transactions.

This is a contract-driven engineering assignment. Each subsystem must have explicit ownership, data contracts, state transitions, failure behavior, and verification.

## 2. Establish the five authoritative contracts

### Contract A — Product Identity

Implement stable identity independently of customer-facing names, URLs, SKUs, and category assignments.

Required entities:

- Product
- Product Variant
- SKU
- Inventory Item
- Product Attribute Definition
- Product Attribute Value
- Variant Attribute Value
- Product Content
- Product Media

Required behavior:

1. Product IDs and variant IDs remain stable through title changes, slug changes, category moves, and content edits.
2. Distinguish a product from its variants and distinguish sellable SKUs from inventory records.
3. Support variant-defining attributes such as size, color, capacity, material, and configuration.
4. Enforce attribute types, allowed values, units, and applicability.
5. Prevent invalid or duplicate SKU assignments within their defined ownership scope.
6. Preserve identity and historical references when products or variants are retired, merged, or replaced.
7. Never use a slug, title, or SKU as the sole permanent product identity.

Deliver:

- Entity definitions and relationships.
- Database constraints and indexes.
- Identity resolution APIs.
- Validation rules.
- Migration and historical-reference behavior.

### Contract B — Publication and Visibility

Implement publication as a controlled, versioned lifecycle.

Required states and transitions must cover:

- Draft
- Validated
- Approved
- Scheduled
- Published
- Unpublished
- Retired

Support storefront-, channel-, and market-specific visibility.

Required behavior:

1. Draft edits must not silently modify the version customers currently see.
2. Publication must validate all required product dependencies.
3. Publishing must create an identifiable publication version.
4. Unpublishing must prevent new customer-facing discovery and purchasing.
5. Scheduled publication must respect its effective time.
6. Rollback must restore a known publication version.
7. An administrative edit based on a stale version must be rejected or explicitly reconciled.
8. A product cannot become purchasable merely because its record exists.

Publication validation must cover identity, variants, SKU mappings, required content, media, pricing eligibility, storefront visibility, and applicable policy constraints.

### Contract C — Offer Resolution

Introduce a distinct Offer layer between the product catalog and the purchase process.

A product describes what something is. An offer determines whether and how it can be purchased under a particular commercial context.

Model the relevant context:

- Product and selected variant
- Storefront and sales channel
- Market and region
- Currency
- Customer eligibility or segment
- Price book
- Promotion eligibility
- Fulfillment context
- Effective time
- Quantity constraints
- Availability and purchasing restrictions

Implement a deterministic offer-resolution service.

The offer result must expose:

- Product and variant identity
- Offer identity or deterministic offer key
- Storefront and market context
- Price and currency
- Price basis and applicable tax treatment
- Promotion information
- Availability and fulfillment constraints
- Minimum and maximum quantities
- Policy and source versions
- Evaluation time and expiration or revalidation information

Required behavior:

1. Price resolution must be reproducible from its inputs and policy versions.
2. Conflicting price assignments must have explicit precedence rules.
3. An expired promotion must not remain silently guaranteed.
4. Inventory availability must not be confused with publication status.
5. An uncertain availability result must not be represented as confirmed.
6. Offers must be scoped correctly across storefronts and markets.
7. Customer-facing IDs must never be trusted as proof of eligibility.
8. Offer resolution must be repeated at the appropriate cart and checkout boundaries.

An offer is not an order commitment. Checkout must produce a validated quote or equivalent purchase commitment with explicit terms and expiration behavior.

### Contract D — Discovery and URL Integrity

Implement product discovery as a set of derived, verifiable representations of authoritative catalog data.

Required subsystems:

- URL and slug registry
- Canonical URL resolver
- Search indexing
- Category and collection projections
- Recommendation candidate retrieval
- Recommendation eligibility
- SEO metadata and structured product data

**URL and slug requirements**

1. Slugs must be unique within their defined storefront/locale scope.
2. Slugs must be normalized consistently.
3. Historical slugs must resolve to the correct product.
4. Slugs must not be recycled to identify unrelated products.
5. Redirect loops and uncontrolled redirect chains must be prevented.
6. Canonical URL generation must use one shared implementation.
7. Product identity must survive slug changes.
8. Variant URLs must resolve to valid variants.
9. Unpublished and retired products must follow explicit access and redirect policies.
10. Internal links, search results, recommendations, and sitemaps must use canonical destinations.

Support a deliberate URL strategy. A descriptive slug, a slug combined with a stable identifier, and storefront/locale-prefixed URLs are all possible policies. Do not hardwire URL identity into the product database.

**Search and category requirements**

- Search results must respect publication and storefront visibility.
- Search prices and availability must be traceable to their source versions.
- Facets and filters must use validated attribute definitions.
- Pagination must behave predictably when indexed records change.
- Unpublished products must not leak through stale search projections.
- Projection rebuilds must not create transactional side effects.
- Search failure must not corrupt authoritative catalog records.

**Recommendation requirements**

Support typed relationship and recommendation categories:

- Related products
- Compatible accessories
- Alternatives
- Upgrades
- Frequently bought together
- Cross-sells
- Upsells
- Personalized recommendations
- Recently viewed
- Trending products
- Sponsored placements

Separate candidate generation, eligibility filtering, ranking, and presentation.

Hard eligibility checks must precede ranking. Reject candidates that are unpublished, outside the permitted storefront or market, invalid, restricted, duplicates, incompatible, or otherwise ineligible.

A recommendation must retain provenance:

- Source product and selected variant
- Candidate product and variant, where applicable
- Relationship or candidate source
- Compatibility evaluation
- Eligibility result
- Ranking policy version
- Storefront and market
- Evaluation time
- Sponsored status, where applicable

Sponsored placements must be identifiable and disclosed. An empty eligible candidate set must produce fewer recommendations, not fabricated or irrelevant substitutes.

### Contract E — Purchase Continuity

Connect product discovery to the actual commercial transaction.

Required journey:

Product Search → Product Page → Variant Selection → Offer Resolution → Cart → Checkout Quote → Order → Historical Purchase Snapshot.

Required behavior:

1. Every stage must preserve product and variant identity.
2. Cart lines must retain enough offer context to detect stale terms.
3. Price, promotion, availability, and eligibility changes must trigger revalidation.
4. Material changes must be communicated before the customer commits.
5. Customers must not unknowingly purchase under silently changed terms.
6. Checkout must establish a validated quote or equivalent transaction boundary.
7. Order lines must preserve immutable purchase-time product, variant, price, tax, promotion, and policy snapshots.
8. Later catalog edits must not rewrite historical purchases.
9. Retired or unavailable variants must be handled explicitly in existing carts.
10. The system must support partial fulfillment, cancellation, and return workflows without destroying product history.

Define explicit cart revalidation outcomes, including:

- Current and valid
- Revalidation required
- Customer action required because terms changed
- Unavailable
- No longer eligible

## 3. Product configuration engine

Do not force complex products into a simplistic product/variant structure.

Implement a configuration model that can support products such as workstations, furniture, machinery, bundles, and configurable equipment.

Model:

- Attribute definitions
- Configuration options
- Allowed values
- Dependencies
- Compatibility constraints
- Required selections
- Mutually exclusive selections
- Price-affecting options
- Inventory-bearing components
- Resolved configurations

A configuration must be validated before it can resolve into a purchasable variant or configured offer.

The resolved configuration must be reproducible and retain a purchase-time snapshot.

Invalid combinations must produce explicit validation results, not silently fall back to a different configuration.

## 4. Product relationship integrity

Build a typed relationship model rather than storing arbitrary arrays of related product IDs.

Relationships must have:

- Source and target identity
- Relationship type
- Applicable storefront or market scope
- Effective dates
- Compatibility conditions
- Evidence or source
- Verification status
- Editorial ownership where applicable
- Version and audit history

A relationship existing in the database does not automatically make its target eligible for customer display.

Variant-specific compatibility must be supported where the relationship requires it.

## 5. API and command contracts

Define and implement explicit read and command interfaces.

Suggested read capabilities:

- `GET /products/{id}`
- `GET /products/{id}/page`
- `GET /products/{id}/variants`
- `POST /offers/resolve`
- `GET /products/{id}/availability`
- `GET /products/{id}/recommendations`
- `GET /products/{id}/url`
- `GET /search/products`
- `GET /categories/{id}/products`

Suggested commands:

- `CreateProduct`
- `UpdateProductDraft`
- `ConfigureVariants`
- `ChangeProductSlug`
- `PublishProduct`
- `UnpublishProduct`
- `RetireProduct`
- `MergeProducts`
- `CreateProductRelationship`
- `ResolveOffer`
- `ValidateCartOffer`

Command contracts must define:

- Actor and authorization scope
- Tenant/storefront scope
- Idempotency behavior
- Expected entity version
- Validation behavior
- State-transition requirements
- Success and conflict responses
- Audit evidence
- Correlation identity
- Synchronous versus asynchronous completion semantics

Do not report an asynchronous operation as completed when it has only been accepted.

## 6. Events, projections, and reconciliation

Implement durable propagation of product-domain changes.

Required events should cover at least:

- ProductCreated
- ProductDraftUpdated
- ProductPublished
- ProductUnpublished
- ProductRetired
- ProductSlugChanged
- ProductVariantChanged
- ProductRelationshipChanged
- ProductPriceChanged
- ProductAvailabilityChanged
- OfferPolicyChanged

Use a transactional outbox or equivalent durable publication mechanism.

Consumers must be idempotent, version-aware, and able to handle duplicate, delayed, and out-of-order events.

Required derived projections:

- Search
- Categories and collections
- Recommendations
- Storefront page data
- URL and sitemap representations

Every projection must carry sufficient source-version and update metadata to identify staleness.

Provide:

- Projection rebuild capability
- Reconciliation against authoritative records
- Detection of missing and divergent records
- Repair workflows
- Quarantine for invalid events or records
- Replay safety

Rebuilding a search index or recommendation projection must never issue charges, create orders, dispatch shipments, or otherwise repeat business side effects.

## 7. Catalog administration, imports, and data quality

Product administration must be treated as a first-class business workflow.

Implement controlled operations for creating, editing, reviewing, publishing, retiring, merging, and importing products.

Bulk import must use a staged process:

1. Identify source and batch.
2. Map and normalize incoming fields.
3. Validate schema and identities.
4. Detect duplicates and conflicts.
5. Preview impact.
6. Apply authorization or approval requirements.
7. Commit versioned changes.
8. Record provenance.
9. Evaluate publication eligibility.
10. Reconcile downstream projections.

Track source system, external record ID, batch ID, transformation version, and field ownership.

An import must not overwrite fields owned by another authority without an explicit conflict policy.

Implement ongoing catalog quality validation, not only validation at initial publication.

Classify findings as critical, policy-dependent, warning, or informational. Provide remediation ownership and auditable, time-bounded waivers where permitted.

## 8. Security and trust boundaries

Validate every product, variant, offer, storefront, and tenant relationship server-side.

Address:

- Stored XSS in product descriptions and rich content
- Unsafe imported supplier content
- Malicious or unsafe media
- Unauthorized price and publication changes
- Cross-tenant catalog leakage
- Unpublished product enumeration
- Forged variant or offer references
- Unauthorized bulk editing
- Recommendation attribution manipulation
- Cache poisoning
- Private media exposure
- Expensive or abusive search requests

Treat imported content and media as untrusted input.

Customer-facing presentation must never be the authority for price, inventory, publication, compatibility, or purchase eligibility.

## 9. Failure handling and observability

Failures must be represented as actionable business conditions, not merely log messages.

Implement identifiable exceptions for:

- Invalid product identity
- Duplicate slug
- Broken historical URL mapping
- Invalid variant/SKU relationship
- Publication dependency failure
- Price resolution conflict
- Stale offer
- Inventory/availability discrepancy
- Ineligible recommendation
- Projection lag
- Failed import
- Reconciliation mismatch
- Unauthorized catalog change

Each actionable exception should carry its affected entity, category, severity, detection time, evidence, owner, attempts, next action, and resolution status.

Provide operational visibility into:

- Publication failures
- Stale search and recommendation projections
- Invalid canonical URLs
- Offer resolution failures
- Cart revalidation failures
- Catalog import errors
- Reconciliation backlog
- Unresolved critical catalog findings

## 10. Required adversarial verification

The engineer must implement automated tests covering these scenarios.

**Scenario A — Product rename**\
A published product is renamed and receives a new slug while customers continue using the old URL. The old URL resolves correctly, the new canonical URL is consistent, and recommendations/search converge without breaking identity.

**Scenario B — Concurrent administration**\
Two administrators edit the same product. A stale write cannot silently overwrite the newer version. Publication cannot publish an unvalidated stale draft.

**Scenario C — Variant integrity**\
A customer selects a variant whose SKU mapping changes during the session. Cart and checkout detect the changed relationship and do not purchase against stale identity.

**Scenario D — Promotion expiration**\
A customer adds a discounted item to the cart before the promotion expires and returns afterward. The system revalidates the offer and communicates changed terms before purchase.

**Scenario E — Inventory race**\
Two customers attempt to purchase the last available unit. The system must not confirm two successful purchases against one unit of inventory.

**Scenario F — Recommendation contamination**\
A stale recommendation references an unpublished, incompatible, or retired product. The candidate is rejected before presentation.

**Scenario G — Publication withdrawal**\
A product is unpublished while search and recommendation projections are stale. New purchase attempts must be rejected by authoritative eligibility checks.

**Scenario H — Storefront separation**\
The same product has different prices, currencies, publication states, and availability across storefronts or markets. No cross-context leakage is permitted.

**Scenario I — Interrupted import**\
A bulk import fails halfway through. The operation can resume safely without duplicate products, destructive overwrites, or inconsistent projections.

**Scenario J — Historical preservation**\
A product title, description, price, SKU mapping, or variant configuration changes after an order. Historical purchase records remain accurate and reconstructible.

**Scenario K — Projection recovery**\
Search and recommendation indexes are deleted and rebuilt from authoritative data and durable events. Rebuilding creates no duplicate business side effects.

**Scenario L — Malicious catalog input**\
Unsafe rich text, media, malformed attributes, and unauthorized field changes are rejected or safely contained.

## 11. Release acceptance criteria

This pass is complete when:

1. The five authoritative contracts are documented and implemented.
2. Product, variant, SKU, inventory item, and offer identities are unambiguous.
3. Publication and visibility transitions are versioned and enforced.
4. Offer resolution is deterministic and context-aware.
5. Slug changes preserve URL continuity.
6. Search and recommendation outputs respect authoritative eligibility.
7. Product configuration is validated before purchase.
8. Cart and checkout revalidate commercial terms.
9. Historical purchase snapshots remain immutable.
10. Product events and projections are durable, idempotent, and recoverable.
11. Administration and imports preserve ownership and provenance.
12. Security boundaries are enforced server-side.
13. All required adversarial tests pass.
14. Operational exceptions and reconciliation are observable.
15. Existing platform functionality remains intact.

Provide evidence for each acceptance criterion. Include automated test results, relevant database constraints, API contract examples, event schemas, and reproducible failure/recovery demonstrations.

## 12. Explicit scope boundaries

Do not turn this pass into an unrestricted commerce rebuild.

**In scope:** Product domain integrity, catalog administration, product detail pages, product identity, variants, offers, URLs/slugs, search/category discovery, recommendation eligibility, configuration, cart continuity, event propagation, data quality, security, and verification.

**Not release blockers:** Machine-learning recommendation ranking, predictive personalization, advanced merchandising experimentation, automated generative content enrichment, and sophisticated relevance optimization.

These can be separate future projects after the foundational contracts are reliable.

Do not introduce unnecessary microservices or speculative infrastructure. Preserve the existing platform architecture and extend it through clear domain ownership and enforceable interfaces.

## 13. Final engineering deliverables

Return:

1. Implemented Product Domain subsystem.
2. Product Domain entity and relationship model.
3. Five authoritative contract specifications.
4. API request/response schemas.
5. Event schemas and propagation behavior.
6. Database constraints and indexes.
7. URL and slug migration strategy.
8. Offer-resolution and purchase-continuity implementation.
9. Administration and import workflows.
10. Automated adversarial test suite.
11. Reconciliation and operational exception tooling.
12. Implementation report mapping every acceptance criterion to concrete evidence.

**Executive directive:** Build the product system as a coherent source of commercial truth, not a collection of disconnected product pages, search results, recommendation widgets, and URL handlers. Every customer-facing representation must resolve back to authoritative product identity and current commercial eligibility. Every accepted purchase must preserve the exact terms under which it was made.

The goal of this pass is to make product integrity an enforceable property of the platform rather than a convention developers are expected to remember.

The commission deliberately establishes the foundations before advanced recommendation intelligence. Once the engineer returns the implementation and test evidence, I can review it against the acceptance criteria and identify actual gaps without expanding the agreed scope.