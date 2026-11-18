// [LAYER: DOMAIN]
//! Theme categories, reusable component definitions, and page template blueprints (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::errors::FabricError;

/// Eight canonical microsite categories covered by the initial and extensible theme library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeCategory {
    PersonalPortfolio,
    SmallBusiness,
    ProfessionalServices,
    CreativeStudio,
    ProductLanding,
    EditorialPublishing,
    CommunityOrg,
    IndependentStorefront,
}

impl ThemeCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PersonalPortfolio => "personal_portfolio",
            Self::SmallBusiness => "small_business",
            Self::ProfessionalServices => "professional_services",
            Self::CreativeStudio => "creative_studio",
            Self::ProductLanding => "product_landing",
            Self::EditorialPublishing => "editorial_publishing",
            Self::CommunityOrg => "community_org",
            Self::IndependentStorefront => "independent_storefront",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::PersonalPortfolio => "Personal & Portfolio",
            Self::SmallBusiness => "Small Business",
            Self::ProfessionalServices => "Professional Services",
            Self::CreativeStudio => "Creative Studio & Artists",
            Self::ProductLanding => "Product Landing",
            Self::EditorialPublishing => "Editorial & Publishing",
            Self::CommunityOrg => "Community & Organization",
            Self::IndependentStorefront => "Independent Storefront",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        let norm = raw.trim().to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "personal_portfolio" | "personal" | "portfolio" => Ok(Self::PersonalPortfolio),
            "small_business" | "business" => Ok(Self::SmallBusiness),
            "professional_services" | "services" | "consulting" => Ok(Self::ProfessionalServices),
            "creative_studio" | "creative" | "studio" | "artist" => Ok(Self::CreativeStudio),
            "product_landing" | "product" | "landing" => Ok(Self::ProductLanding),
            "editorial_publishing" | "editorial" | "publishing" | "magazine" => {
                Ok(Self::EditorialPublishing)
            }
            "community_org" | "community" | "organization" | "org" => Ok(Self::CommunityOrg),
            "independent_storefront" | "storefront" | "commerce" | "shop" => {
                Ok(Self::IndependentStorefront)
            }
            _ => Err(FabricError::BadRequest(format!(
                "unsupported theme category '{raw}'"
            ))),
        }
    }
}

/// Reusable section component blueprint supported by a theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeComponentSpec {
    pub component_id: String,
    pub kind: String,
    pub label: String,
    pub description: String,
    pub default_props: serde_json::Value,
}

/// Page composition template bundled with a theme for standalone previews or optional page seeding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePageTemplate {
    pub template_id: String,
    pub slug: String,
    pub title: String,
    pub badge: String,
    pub summary: String,
    pub body: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nav_placement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nav_group: Option<String>,
}
