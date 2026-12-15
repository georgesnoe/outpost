use uuid::{Uuid, Version};

/// Generates an Outpost identifier (UUIDv7).
pub fn new_id() -> Uuid {
  Uuid::now_v7()
}

pub fn is_uuid_v7(value: &str) -> bool {
  Uuid::parse_str(value)
    .is_ok_and(|id| id.get_version() == Some(Version::SortRand))
}

pub fn normalize_email(value: &str) -> Result<String, super::AuthError> {
  let normalized = value.trim().to_ascii_lowercase();
  if normalized.is_empty() || normalized.len() > 320 {
    return Err(super::AuthError::validation(
      "email",
      "email address is invalid",
    ));
  }
  if normalized.chars().any(char::is_whitespace) {
    return Err(super::AuthError::validation(
      "email",
      "email address is invalid",
    ));
  }
  let Some((local, domain)) = normalized.split_once('@') else {
    return Err(super::AuthError::validation(
      "email",
      "email address is invalid",
    ));
  };
  if local.is_empty()
    || domain.is_empty()
    || domain.contains('@')
    || !domain.contains('.')
    || domain.starts_with('.')
    || domain.ends_with('.')
    || local.starts_with('.')
    || local.ends_with('.')
  {
    return Err(super::AuthError::validation(
      "email",
      "email address is invalid",
    ));
  }
  Ok(normalized)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn generated_identifiers_are_uuid_v7() {
    let first = new_id();
    let second = new_id();
    assert_eq!(first.get_version(), Some(Version::SortRand));
    assert!(is_uuid_v7(&first.to_string()));
    assert!(second >= first);
  }

  #[test]
  fn emails_are_normalized_and_validated() {
    assert_eq!(
      normalize_email("  Person@Example.COM ").unwrap(),
      "person@example.com"
    );
    for invalid in ["", "plain", "@example.com", "a@b", "a b@example.com"] {
      assert!(normalize_email(invalid).is_err(), "{invalid}");
    }
  }
}
