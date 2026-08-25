//! JWT 工具
//!
//! 提供 Token 的生成、验证和解析功能。

use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config::JwtConfig;

/// JWT Claims
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    /// 主题（用户ID）
    pub sub: String,
    /// 用户名
    pub username: String,
    /// 签发时间
    pub iat: i64,
    /// 过期时间
    pub exp: i64,
    /// Token 类型：access / refresh
    pub token_type: String,
}

impl Claims {
    /// 创建访问 Token Claims
    pub fn access_token(user_id: Uuid, username: &str, config: &JwtConfig) -> Self {
        let now = Utc::now();
        Self {
            sub: user_id.to_string(),
            username: username.to_string(),
            iat: now.timestamp(),
            exp: (now + Duration::minutes(config.access_token_expire_minutes as i64)).timestamp(),
            token_type: "access".to_string(),
        }
    }

    /// 创建刷新 Token Claims
    pub fn refresh_token(user_id: Uuid, username: &str, config: &JwtConfig) -> Self {
        let now = Utc::now();
        Self {
            sub: user_id.to_string(),
            username: username.to_string(),
            iat: now.timestamp(),
            exp: (now + Duration::days(config.refresh_token_expire_days as i64)).timestamp(),
            token_type: "refresh".to_string(),
        }
    }

    /// 获取用户 ID
    pub fn user_id(&self) -> anyhow::Result<Uuid> {
        Uuid::parse_str(&self.sub).map_err(|e| anyhow::anyhow!("无效的用户ID: {}", e))
    }
}

/// Token 对（访问 Token + 刷新 Token）
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
}

/// JWT 服务
#[derive(Clone)]
pub struct JwtService {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    config: JwtConfig,
}

impl JwtService {
    /// 创建 JWT 服务
    pub fn new(config: &JwtConfig) -> Self {
        let encoding_key = EncodingKey::from_secret(config.secret.as_bytes());
        let decoding_key = DecodingKey::from_secret(config.secret.as_bytes());

        Self {
            encoding_key,
            decoding_key,
            config: config.clone(),
        }
    }

    /// 生成 Token 对
    pub fn generate_tokens(&self, user_id: Uuid, username: &str) -> anyhow::Result<TokenPair> {
        let access_claims = Claims::access_token(user_id, username, &self.config);
        let refresh_claims = Claims::refresh_token(user_id, username, &self.config);

        let access_token = encode(&Header::default(), &access_claims, &self.encoding_key)?;
        let refresh_token = encode(&Header::default(), &refresh_claims, &self.encoding_key)?;

        Ok(TokenPair {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.config.access_token_expire_minutes * 60,
        })
    }

    /// 验证 Token 并返回 Claims
    pub fn verify(&self, token: &str) -> anyhow::Result<Claims> {
        let validation = Validation::default();
        let token_data = decode::<Claims>(token, &self.decoding_key, &validation)?;
        Ok(token_data.claims)
    }

    /// 验证访问 Token
    pub fn verify_access_token(&self, token: &str) -> anyhow::Result<Claims> {
        let claims = self.verify(token)?;
        if claims.token_type != "access" {
            return Err(anyhow::anyhow!("无效的 Token 类型，需要 access token"));
        }
        Ok(claims)
    }

    /// 验证刷新 Token
    pub fn verify_refresh_token(&self, token: &str) -> anyhow::Result<Claims> {
        let claims = self.verify(token)?;
        if claims.token_type != "refresh" {
            return Err(anyhow::anyhow!("无效的 Token 类型，需要 refresh token"));
        }
        Ok(claims)
    }
}
