<!-- [LAYER: UI] -->
# Engineering Commission: Microsite Theme & Template System

**From:** Executive Chair, MAJO  
**To:** Engineering Agent  
**Priority:** New Product Capability  
**Commission Type:** Architecture, Implementation Planning, and Engineering Delivery

## 1. Executive Directive

Commission the design and implementation of a reusable theme and page-template system for the microsite platform.

The objective is to enable users to browse, preview, select, customize, and implement professionally designed website themes on their own microsites without requiring them to independently design or engineer every page.

Think of the experience as a combination of the Shopify Theme Store and WordPress theme ecosystem, adapted to our microsite architecture.

A theme should be treated as a structured, portable configuration rather than an independently maintained website implementation.

The platform should support a growing library of visual identities, page layouts, and reusable design compositions.

## 2. Core Product Concept

Users should be able to:

1. Browse a library of available themes.
2. Preview a theme before selecting it.
3. Explore its supported page templates and visual components.
4. Select a theme that reflects their brand, business, project, or personal identity.
5. Apply the theme to their existing microsite.
6. Customize supported design properties without modifying the underlying rendering infrastructure.
7. Change or replace themes without rebuilding their site content.

The system should separate content, presentation, and rendering responsibilities.

**A theme describes how a site looks. It should not own the site's underlying business logic or content.**

## 3. Theme Serialization

Investigate and implement a structured JSON/JSONB representation for themes and page templates.

The schema should accommodate, where appropriate:

- Theme metadata and identifiers.
- Theme name, description, category, and version.
- Color palettes and semantic design tokens.
- Typography systems and font configurations.
- Spacing, sizing, borders, and visual treatments.
- Page templates and page composition.
- Component definitions and configuration.
- Navigation and layout structures.
- Responsive behavior and breakpoint configurations.
- Asset references and media configuration.
- Theme-level defaults and user-overridable properties.

Evaluate whether themes should be stored as individual versioned documents, normalized relational records, JSONB documents, or a hybrid architecture.

Avoid unnecessary schema complexity. The selected architecture should support extensibility, validation, versioning, and reliable theme application.

## 4. Initial Template Library

Commission the engineering agent to generate an initial collection of distinct theme concepts and page templates.

Explore categories such as:

- Personal websites and portfolios.
- Small business websites.
- Professional services.
- Creative studios and independent artists.
- Product landing pages.
- Editorial and publishing sites.
- Community and organization websites.
- Independent storefronts.

The initial collection should demonstrate meaningful visual diversity rather than simply recoloring the same layout.

Templates should be composed from reusable components wherever practical.

The objective is a useful initial library, not an arbitrary volume of nearly identical themes.

## 5. Theme Discovery and Selection Experience

Design a theme browsing interface that allows users to discover and evaluate themes.

The experience should include:

- Theme gallery.
- Category and style filtering.
- Visual previews.
- Theme descriptions and metadata.
- Preview of representative page templates.
- Theme selection and application.
- Clear indication of the currently active theme.

The browsing experience should make visual identity selection accessible to users without professional design or engineering backgrounds.

Consider how users can recognize a suitable theme quickly without having to understand its underlying configuration.

## 6. Theme Application and Rendering

Implement the mechanism through which a selected theme is applied to a user's microsite.

The rendering system should interpret the theme configuration and apply its design system and page templates to the existing site.

Preserve separation between:

- User-owned content.
- Site configuration.
- Theme configuration.
- Rendering infrastructure.

Theme application must not inadvertently overwrite user content.

Investigate how existing microsites can adopt, update, or replace themes safely.

Consider rollback, compatibility, version migration, and preservation of user customizations.

## 7. Traditional ML Research Opportunity

Evaluate opportunities for conventional machine learning within the theme discovery and recommendation experience.

Potential research directions include:

- Theme classification.
- Visual-style clustering.
- Similarity-based theme discovery.
- Recommendation based on user-selected preferences.
- Ranking based on observed browsing and selection behavior.

Do not introduce agent orchestration simply because it is available.

Where conventional statistical or machine-learning methods are sufficient, prefer those methods.

This is an exploratory research direction, not a prerequisite for delivering the initial theme system.

## 8. Engineering Investigation

Before implementation, investigate the existing platform architecture.

Identify:

- Existing microsite rendering mechanisms.
- Current page and component schemas.
- Existing styling and design-token infrastructure.
- Persistence and configuration models.
- User/site ownership boundaries.
- Existing provisioning and deployment workflows.
- Existing frontend and administrative interfaces.
- Any existing functionality that can be reused.

Do not create a parallel architecture when an existing subsystem can reasonably support the requirement.

Do not assume that the platform needs a new service, microservice, or orchestration layer.

Prefer integration with the existing architecture.

## 9. Quality and Acceptance Criteria

The commission is considered complete when the following capabilities are implemented and verified:

1. A documented, validated theme schema exists.
2. Themes and page templates can be persisted and retrieved.
3. An initial collection of distinct themes is available.
4. Users can browse and preview themes.
5. Users can select and apply a theme to an existing microsite.
6. Theme application preserves existing user content.
7. Theme configurations support versioning and a defined compatibility strategy.
8. The rendering system correctly interprets theme configurations.
9. Responsive layouts are verified.
10. Relevant automated tests cover theme validation, persistence, rendering, application, and regression behavior.
11. Documentation explains the architecture, schema, theme lifecycle, and extension mechanisms.

Provide evidence of implementation through the repository's existing test, audit, and documentation conventions.

## 10. Deliverables

Produce:

- Architecture investigation and implementation findings.
- Theme schema and serialization specification.
- Initial theme/template collection.
- Theme browsing and preview interface.
- Theme application and rendering implementation.
- Persistence and versioning mechanisms.
- Automated test coverage.
- Engineering report documenting implementation, decisions, and verified outcomes.

## 11. Operating Instructions

Work within the existing repository and established engineering conventions.

Use parallel investigation where it materially improves throughput, but avoid introducing unnecessary agent hierarchies or additional coordination infrastructure.

Do not expand the commission into unrelated platform refactoring.

Distinguish required implementation work from optional future opportunities.

Do not move the acceptance criteria after completion.

If a genuine architectural blocker is discovered, document the evidence, explain the impact, and propose the smallest reasonable resolution.

---

**Executive Chair's Closing Directive**

The broader objective is to make independent web presence easier to create, personalize, and maintain.

Users should not need to become designers, frontend engineers, or infrastructure operators to establish a recognizable digital identity.

Build the infrastructure that makes this possible.

**Commission authorized.**

— MAJO  
Executive Chair