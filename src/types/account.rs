use serde::Deserialize;
use sqlx::Type;

use crate::error::{Error, Result};

const MIN_PASSWORD_LENGTH: usize = 8;

#[derive(Type, Debug, Clone, Copy, PartialEq, Eq)]
#[sqlx(transparent)]
pub struct AccountId(i32);

pub struct Session {
    pub account_id: AccountId,
}

pub struct Account {
    pub id: AccountId,
    pub password_hash: String,
}

#[derive(Deserialize)]
pub struct Credentials {
    email: String,
    pub password: String,
}

impl Credentials {
    pub fn email(&self) -> String {
        self.email.trim().to_lowercase()
    }
    pub fn validate(&self) -> Result<()> {
        let email = self.email();
        let valid_email = !email.contains(char::is_whitespace)
            && email
                .split_once('@')
                .is_some_and(|(name, domain)| !name.is_empty() && !domain.is_empty() && !domain.contains('@'));
        if !valid_email {
            return Err(Error::InvalidEmail);
        }
        if self.password.chars().count() < MIN_PASSWORD_LENGTH {
            return Err(Error::PasswordTooShort);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credentials(email: &str, password: &str) -> Credentials {
        Credentials {
            email: email.to_string(),
            password: password.to_string(),
        }
    }
    #[test]
    fn email_is_normalized() {
        assert_eq!(credentials(" Test@Email.com ", "").email(), "test@email.com");
    }
    #[test]
    fn validation() {
        assert!(credentials("test@email.com", "password").validate().is_ok());
        for email in ["", "test", "@email.com", "test@", "a b@email.com", "a@b@c"] {
            let result = credentials(email, "password").validate();
            assert!(matches!(result, Err(Error::InvalidEmail)), "{email}");
        }
        let result = credentials("test@email.com", "short").validate();
        assert!(matches!(result, Err(Error::PasswordTooShort)));
    }
}
