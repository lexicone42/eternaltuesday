//! CloudFormation template synthesis — the typed-Rust replacement for the CDK
//! site stack (apps/afterdark-infra/lib/afterdark-site-stack.ts + constructs).
//!
//! Behavior is a faithful port: SecureBucket, DNS-validated ACM cert, OAC,
//! ResponseHeadersPolicy (CSP from csp-config.ts), CachePolicy, the
//! directory-index URL-rewrite CloudFront Function, error responses, A/AAAA
//! aliases, CloudWatch alarms, and the same four stack outputs (same export
//! names, so nothing consuming them notices the CDK is gone).

use serde_json::{Value, json};

/// CloudFront's fixed hosted zone id for alias records (global constant).
const CLOUDFRONT_ZONE_ID: &str = "Z2FDTNDATAQYW2";

/// The CSP — single source of truth ported from lib/shared/csp-config.ts.
/// MUST stay byte-identical to what the live distribution serves.
pub fn csp() -> String {
    [
        "default-src 'self'",
        // 'wasm-unsafe-eval' is the scoped allowance for the Leptos sheet
        // (WebAssembly.instantiate) — see docs/design-leptos-character-sheet.md.
        "script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'",
        "style-src 'self' 'unsafe-inline'",
        "img-src 'self' data: https:",
        "font-src 'self' data:",
        "connect-src 'self'",
        "frame-ancestors 'none'",
        "base-uri 'self'",
        "form-action 'self'",
        "upgrade-insecure-requests",
    ]
    .join("; ")
}

/// The directory-index rewrite (cloudfront-js-2.0). /path/ and extensionless
/// /path both serve /path/index.html from the S3 REST origin.
const URL_REWRITE_JS: &str = r#"
function handler(event) {
  var request = event.request;
  var uri = request.uri;

  // If URI ends with / or has no extension, append index.html
  if (uri.endsWith('/')) {
    request.uri += 'index.html';
  } else if (!uri.includes('.')) {
    request.uri += '/index.html';
  }

  return request;
}
"#;

/// Parameters for the ONE-TIME, locally-bootstrapped auth stack.
/// This stack holds every identity-bearing resource (Cognito, IAM, sessions,
/// secret, the Lambda) so the CI role never needs create powers over any of
/// them — its steady-state delta is lambda:UpdateFunctionCode on one ARN.
pub struct AuthParams {
    /// S3 bucket/key of the initial token-handler bootstrap zip.
    pub lambda_s3_bucket: String,
    pub lambda_s3_key: String,
    /// Cognito domain prefix (globally unique in the region).
    pub cognito_domain_prefix: String,
    /// Cookie / passkey-RP apex domain (e.g. eternaltuesday.com).
    pub apex_domain: String,
    /// The site the OAuth callback returns to.
    pub site_domain: String,
    /// The GM's email — seeded as the first user, in both groups.
    pub gm_email: String,
}

/// Synthesize the standalone auth stack (bootstrapped locally, once).
pub fn auth_stack(a: &AuthParams) -> Value {
    let domain = &a.site_domain;
    json!({
        "AWSTemplateFormatVersion": "2010-09-09",
        "Description": format!("Afterdark auth: Cognito + l42 token handler for {domain} (synthesized by crates/deploy; bootstrapped locally)"),
        "Resources": {
            "UserPool": {
                "Type": "AWS::Cognito::UserPool",
                "DeletionPolicy": "Retain",
                "UpdateReplacePolicy": "Retain",
                "Properties": {
                    "UserPoolName": { "Fn::Sub": "${AWS::StackName}-users" },
                    "UsernameAttributes": ["email"],
                    "AutoVerifiedAttributes": ["email"],
                    "DeletionProtection": "ACTIVE",
                    "Policies": {
                        "PasswordPolicy": { "MinimumLength": 12 },
                        "SignInPolicy": { "AllowedFirstAuthFactors": ["PASSWORD", "WEB_AUTHN"] }
                    },
                    "WebAuthnRelyingPartyID": a.apex_domain,
                    "WebAuthnUserVerification": "preferred",
                    "AdminCreateUserConfig": { "AllowAdminCreateUserOnly": true },
                    "UserPoolTier": "ESSENTIALS",
                    "Schema": [
                        { "Name": "email", "Required": true, "Mutable": true },
                        { "Name": "characterSlug", "AttributeDataType": "String", "Mutable": true,
                          "StringAttributeConstraints": { "MinLength": "0", "MaxLength": "64" } }
                    ]
                }
            },
            "UserPoolClient": {
                "Type": "AWS::Cognito::UserPoolClient",
                "Properties": {
                    "ClientName": { "Fn::Sub": "${AWS::StackName}-client" },
                    "UserPoolId": { "Ref": "UserPool" },
                    "GenerateSecret": false,
                    "ExplicitAuthFlows": ["ALLOW_USER_AUTH", "ALLOW_USER_SRP_AUTH", "ALLOW_REFRESH_TOKEN_AUTH"],
                    "AllowedOAuthFlowsUserPoolClient": true,
                    "AllowedOAuthFlows": ["code"],
                    "AllowedOAuthScopes": ["email", "openid", "profile", "aws.cognito.signin.user.admin"],
                    "CallbackURLs": [format!("https://{domain}/auth/callback")],
                    "LogoutURLs": [format!("https://{domain}/")],
                    "SupportedIdentityProviders": ["COGNITO"],
                    "PreventUserExistenceErrors": "ENABLED"
                }
            },
            "UserPoolDomain": {
                "Type": "AWS::Cognito::UserPoolDomain",
                "Properties": { "Domain": a.cognito_domain_prefix, "UserPoolId": { "Ref": "UserPool" } }
            },
            "GmGroup": {
                "Type": "AWS::Cognito::UserPoolGroup",
                "Properties": { "GroupName": "gm", "Precedence": 1, "Description": "Game master — full access; implicit player", "UserPoolId": { "Ref": "UserPool" } }
            },
            "PlayerGroup": {
                "Type": "AWS::Cognito::UserPoolGroup",
                "Properties": { "GroupName": "player", "Precedence": 10, "Description": "Player — reads all, writes own", "UserPoolId": { "Ref": "UserPool" } }
            },
            "GmUser": {
                "Type": "AWS::Cognito::UserPoolUser",
                "Properties": {
                    "UserPoolId": { "Ref": "UserPool" },
                    "Username": a.gm_email,
                    "DesiredDeliveryMediums": ["EMAIL"],
                    "UserAttributes": [
                        { "Name": "email", "Value": a.gm_email },
                        { "Name": "email_verified", "Value": "true" },
                        { "Name": "custom:characterSlug", "Value": "radek" }
                    ]
                }
            },
            "GmUserInGm": {
                "Type": "AWS::Cognito::UserPoolUserToGroupAttachment",
                "DependsOn": ["GmUser", "GmGroup"],
                "Properties": { "UserPoolId": { "Ref": "UserPool" }, "GroupName": "gm", "Username": a.gm_email }
            },
            "GmUserInPlayer": {
                "Type": "AWS::Cognito::UserPoolUserToGroupAttachment",
                "DependsOn": ["GmUser", "PlayerGroup"],
                "Properties": { "UserPoolId": { "Ref": "UserPool" }, "GroupName": "player", "Username": a.gm_email }
            },
            "SessionsTable": {
                "Type": "AWS::DynamoDB::Table",
                "DeletionPolicy": "Retain",
                "UpdateReplacePolicy": "Retain",
                "Properties": {
                    "TableName": { "Fn::Sub": "${AWS::StackName}-sessions" },
                    "BillingMode": "PAY_PER_REQUEST",
                    "AttributeDefinitions": [{ "AttributeName": "session_id", "AttributeType": "S" }],
                    "KeySchema": [{ "AttributeName": "session_id", "KeyType": "HASH" }],
                    "TimeToLiveSpecification": { "AttributeName": "ttl", "Enabled": true }
                }
            },
            "SessionSecret": {
                "Type": "AWS::SecretsManager::Secret",
                "Properties": {
                    "Name": { "Fn::Sub": "${AWS::StackName}/session-secret" },
                    "GenerateSecretString": { "PasswordLength": 64, "ExcludePunctuation": true }
                }
            },
            "TokenHandlerRole": {
                "Type": "AWS::IAM::Role",
                "Properties": {
                    "RoleName": { "Fn::Sub": "${AWS::StackName}-token-handler" },
                    "AssumeRolePolicyDocument": {
                        "Version": "2012-10-17",
                        "Statement": [{ "Effect": "Allow", "Principal": { "Service": "lambda.amazonaws.com" }, "Action": "sts:AssumeRole" }]
                    },
                    "ManagedPolicyArns": ["arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole"],
                    "Policies": [{
                        "PolicyName": "sessions",
                        "PolicyDocument": {
                            "Version": "2012-10-17",
                            "Statement": [{
                                "Effect": "Allow",
                                "Action": ["dynamodb:GetItem", "dynamodb:PutItem", "dynamodb:UpdateItem", "dynamodb:DeleteItem"],
                                "Resource": { "Fn::GetAtt": ["SessionsTable", "Arn"] }
                            }]
                        }
                    }]
                }
            },
            "TokenHandler": {
                "Type": "AWS::Lambda::Function",
                "Properties": {
                    "FunctionName": { "Fn::Sub": "${AWS::StackName}-token-handler" },
                    "Runtime": "provided.al2023",
                    "Architectures": ["arm64"],
                    "Handler": "bootstrap",
                    "MemorySize": 256,
                    "Timeout": 15,
                    "Role": { "Fn::GetAtt": ["TokenHandlerRole", "Arn"] },
                    "Code": { "S3Bucket": a.lambda_s3_bucket, "S3Key": a.lambda_s3_key },
                    "Environment": { "Variables": {
                        "COGNITO_CLIENT_ID": { "Ref": "UserPoolClient" },
                        "COGNITO_USER_POOL_ID": { "Ref": "UserPool" },
                        "COGNITO_DOMAIN": format!("{}.auth.us-east-1.amazoncognito.com", a.cognito_domain_prefix),
                        "SESSION_SECRET": { "Fn::Sub": "{{resolve:secretsmanager:${SessionSecret}}}" },
                        "SESSION_BACKEND": "dynamodb",
                        "DYNAMODB_TABLE": { "Ref": "SessionsTable" },
                        "SESSION_HTTPS_ONLY": "true",
                        "FRONTEND_URL": format!("https://{domain}"),
                        "COOKIE_DOMAIN": format!(".{}", a.apex_domain),
                        "AUTH_PATH_PREFIX": "/auth"
                    }}
                }
            },
            "TokenHandlerUrl": {
                "Type": "AWS::Lambda::Url",
                "Properties": { "TargetFunctionArn": { "Fn::GetAtt": ["TokenHandler", "Arn"] }, "AuthType": "NONE" }
            },
            "TokenHandlerUrlPermission": {
                "Type": "AWS::Lambda::Permission",
                "Properties": {
                    "FunctionName": { "Fn::GetAtt": ["TokenHandler", "Arn"] },
                    "Action": "lambda:InvokeFunctionUrl",
                    "Principal": "*",
                    "FunctionUrlAuthType": "NONE"
                }
            }
        },
        "Outputs": {
            "FunctionUrlDomainOutput": {
                "Description": "Token handler Function URL host (for the CloudFront origin)",
                "Value": { "Fn::Select": [2, { "Fn::Split": ["/", { "Fn::GetAtt": ["TokenHandlerUrl", "FunctionUrl"] }] }] },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-FunctionUrlDomain" } }
            },
            "TokenHandlerNameOutput": {
                "Description": "Lambda function name (CI updates its code, nothing else)",
                "Value": { "Ref": "TokenHandler" },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-TokenHandlerName" } }
            },
            "UserPoolIdOutput": {
                "Description": "Cognito user pool id",
                "Value": { "Ref": "UserPool" },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-UserPoolId" } }
            },
            "UserPoolClientIdOutput": {
                "Description": "Cognito app client id",
                "Value": { "Ref": "UserPoolClient" },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-UserPoolClientId" } }
            }
        }
    })
}

/// Add the /auth/* origin + behavior to a site template. The Function URL
/// host comes from the auth stack's outputs — the site stack owns no auth
/// resources, so CI needs no auth-resource permissions.
pub fn add_auth_routing(tpl: &mut Value, function_url_domain: &str) {
    let dist = tpl["Resources"]["Distribution"]["Properties"]["DistributionConfig"]
        .as_object_mut()
        .expect("distribution config");
    dist["Origins"].as_array_mut().expect("origins").push(json!({
        "Id": "token-handler",
        "DomainName": function_url_domain,
        "CustomOriginConfig": { "OriginProtocolPolicy": "https-only", "OriginSSLProtocols": ["TLSv1.2"] }
    }));
    dist.insert("CacheBehaviors".into(), json!([{
        "PathPattern": "/auth/*",
        "TargetOriginId": "token-handler",
        "ViewerProtocolPolicy": "https-only",
        "AllowedMethods": ["GET", "HEAD", "OPTIONS", "PUT", "POST", "PATCH", "DELETE"],
        "CachedMethods": ["GET", "HEAD"],
        "Compress": true,
        "CachePolicyId": "4135ea2d-6df8-44a3-9df3-4b5a84be39ad",
        "OriginRequestPolicyId": "b689b0a8-53d0-40ab-baf2-68738e2966ac"
    }]));
}

/// Synthesize the complete site-stack template.
pub fn site_stack(domain: &str, hosted_zone_id: &str) -> Value {
    let alarm_5xx_desc = "CloudFront 5xx errors exceeded 1% - indicates origin/server problems";
    let alarm_4xx_desc = "CloudFront 4xx errors exceeded 5% - may indicate broken links or attacks";

    json!({
        "AWSTemplateFormatVersion": "2010-09-09",
        "Description": format!("The Afterdark, forged in Rust: S3 + CloudFront + Route53 + ACM for {domain} (synthesized by crates/deploy)"),

        "Resources": {
            // ---- SecureBucket (constructs/secure-bucket.ts) ----
            "SiteBucket": {
                "Type": "AWS::S3::Bucket",
                "DeletionPolicy": "Retain",
                "UpdateReplacePolicy": "Retain",
                "Properties": {
                    "PublicAccessBlockConfiguration": {
                        "BlockPublicAcls": true,
                        "BlockPublicPolicy": true,
                        "IgnorePublicAcls": true,
                        "RestrictPublicBuckets": true
                    },
                    "BucketEncryption": {
                        "ServerSideEncryptionConfiguration": [
                            { "ServerSideEncryptionByDefault": { "SSEAlgorithm": "AES256" } }
                        ]
                    },
                    "VersioningConfiguration": { "Status": "Enabled" },
                    "OwnershipControls": {
                        "Rules": [{ "ObjectOwnership": "BucketOwnerEnforced" }]
                    },
                    "LifecycleConfiguration": {
                        "Rules": [{
                            "Id": "CleanupOldVersions",
                            "Status": "Enabled",
                            "NoncurrentVersionExpiration": { "NoncurrentDays": 30 },
                            "AbortIncompleteMultipartUpload": { "DaysAfterInitiation": 7 }
                        }]
                    }
                }
            },

            // enforceSSL deny + CloudFront OAC read access
            "SiteBucketPolicy": {
                "Type": "AWS::S3::BucketPolicy",
                "Properties": {
                    "Bucket": { "Ref": "SiteBucket" },
                    "PolicyDocument": {
                        "Version": "2012-10-17",
                        "Statement": [
                            {
                                "Sid": "EnforceSSL",
                                "Effect": "Deny",
                                "Principal": "*",
                                "Action": "s3:*",
                                "Resource": [
                                    { "Fn::GetAtt": ["SiteBucket", "Arn"] },
                                    { "Fn::Sub": "${SiteBucket.Arn}/*" }
                                ],
                                "Condition": { "Bool": { "aws:SecureTransport": "false" } }
                            },
                            {
                                "Sid": "AllowCloudFrontOAC",
                                "Effect": "Allow",
                                "Principal": { "Service": "cloudfront.amazonaws.com" },
                                "Action": "s3:GetObject",
                                "Resource": { "Fn::Sub": "${SiteBucket.Arn}/*" },
                                "Condition": {
                                    "StringEquals": {
                                        "AWS:SourceArn": {
                                            "Fn::Sub": "arn:aws:cloudfront::${AWS::AccountId}:distribution/${Distribution}"
                                        }
                                    }
                                }
                            }
                        ]
                    }
                }
            },

            // ---- ACM certificate, DNS-validated in-stack ----
            "Certificate": {
                "Type": "AWS::CertificateManager::Certificate",
                "Properties": {
                    "DomainName": domain,
                    "ValidationMethod": "DNS",
                    "DomainValidationOptions": [{
                        "DomainName": domain,
                        "HostedZoneId": hosted_zone_id
                    }]
                }
            },

            // ---- CloudFront plumbing (constructs/cdn-distribution.ts) ----
            "OriginAccessControl": {
                "Type": "AWS::CloudFront::OriginAccessControl",
                "Properties": {
                    "OriginAccessControlConfig": {
                        "Name": { "Fn::Sub": "${AWS::StackName}-oac" },
                        "OriginAccessControlOriginType": "s3",
                        "SigningBehavior": "always",
                        "SigningProtocol": "sigv4"
                    }
                }
            },

            "SecurityHeadersPolicy": {
                "Type": "AWS::CloudFront::ResponseHeadersPolicy",
                "Properties": {
                    "ResponseHeadersPolicyConfig": {
                        "Name": { "Fn::Sub": "${AWS::StackName}-security-headers" },
                        "Comment": "Security headers for static site (OWASP best practices)",
                        "SecurityHeadersConfig": {
                            "StrictTransportSecurity": {
                                "AccessControlMaxAgeSec": 31536000,
                                "IncludeSubdomains": true,
                                "Preload": true,
                                "Override": true
                            },
                            "ContentTypeOptions": { "Override": true },
                            "FrameOptions": { "FrameOption": "DENY", "Override": true },
                            "ReferrerPolicy": {
                                "ReferrerPolicy": "strict-origin-when-cross-origin",
                                "Override": true
                            },
                            "XSSProtection": { "Protection": true, "ModeBlock": true, "Override": true },
                            "ContentSecurityPolicy": {
                                "ContentSecurityPolicy": csp(),
                                "Override": true
                            }
                        },
                        "CustomHeadersConfig": {
                            "Items": [{
                                "Header": "Permissions-Policy",
                                "Value": "geolocation=(), microphone=(), camera=()",
                                "Override": true
                            }]
                        }
                    }
                }
            },

            "StaticCachePolicy": {
                "Type": "AWS::CloudFront::CachePolicy",
                "Properties": {
                    "CachePolicyConfig": {
                        "Name": { "Fn::Sub": "${AWS::StackName}-static-cache" },
                        "Comment": "Cache policy for static site assets",
                        "DefaultTTL": 86400,
                        "MinTTL": 0,
                        "MaxTTL": 31536000,
                        "ParametersInCacheKeyAndForwardedToOrigin": {
                            "EnableAcceptEncodingGzip": true,
                            "EnableAcceptEncodingBrotli": true,
                            "QueryStringsConfig": { "QueryStringBehavior": "all" },
                            "HeadersConfig": { "HeaderBehavior": "none" },
                            "CookiesConfig": { "CookieBehavior": "none" }
                        }
                    }
                }
            },

            "UrlRewriteFunction": {
                "Type": "AWS::CloudFront::Function",
                "Properties": {
                    "Name": { "Fn::Sub": "${AWS::StackName}-url-rewrite" },
                    "AutoPublish": true,
                    "FunctionCode": URL_REWRITE_JS,
                    "FunctionConfig": {
                        "Comment": "Rewrite directory URLs to serve index.html",
                        "Runtime": "cloudfront-js-2.0"
                    }
                }
            },

            "Distribution": {
                "Type": "AWS::CloudFront::Distribution",
                "Properties": {
                    "DistributionConfig": {
                        "Enabled": true,
                        "Comment": { "Fn::Sub": "${AWS::StackName} (deployed by crates/deploy)" },
                        "Aliases": [domain],
                        "DefaultRootObject": "index.html",
                        "HttpVersion": "http2and3",
                        "IPV6Enabled": true,
                        "PriceClass": "PriceClass_100",
                        "ViewerCertificate": {
                            "AcmCertificateArn": { "Ref": "Certificate" },
                            "SslSupportMethod": "sni-only",
                            "MinimumProtocolVersion": "TLSv1.2_2021"
                        },
                        "Origins": [{
                            "Id": "s3-origin",
                            "DomainName": { "Fn::GetAtt": ["SiteBucket", "RegionalDomainName"] },
                            "OriginAccessControlId": { "Fn::GetAtt": ["OriginAccessControl", "Id"] },
                            "S3OriginConfig": { "OriginAccessIdentity": "" }
                        }],
                        "DefaultCacheBehavior": {
                            "TargetOriginId": "s3-origin",
                            "ViewerProtocolPolicy": "redirect-to-https",
                            "AllowedMethods": ["GET", "HEAD", "OPTIONS"],
                            "CachedMethods": ["GET", "HEAD", "OPTIONS"],
                            "Compress": true,
                            "CachePolicyId": { "Ref": "StaticCachePolicy" },
                            "ResponseHeadersPolicyId": { "Ref": "SecurityHeadersPolicy" },
                            "FunctionAssociations": [{
                                "EventType": "viewer-request",
                                "FunctionARN": { "Fn::GetAtt": ["UrlRewriteFunction", "FunctionARN"] }
                            }]
                        },
                        "CustomErrorResponses": [
                            {
                                "ErrorCode": 404,
                                "ResponseCode": 404,
                                "ResponsePagePath": "/404.html",
                                "ErrorCachingMinTTL": 300
                            },
                            {
                                "ErrorCode": 403,
                                "ResponseCode": 404,
                                "ResponsePagePath": "/404.html",
                                "ErrorCachingMinTTL": 300
                            }
                        ]
                    }
                }
            },

            // ---- DNS (constructs/dns-records.ts): A + AAAA aliases ----
            "AliasRecord": {
                "Type": "AWS::Route53::RecordSet",
                "Properties": {
                    "HostedZoneId": hosted_zone_id,
                    "Name": format!("{domain}."),
                    "Type": "A",
                    "AliasTarget": {
                        "DNSName": { "Fn::GetAtt": ["Distribution", "DomainName"] },
                        "HostedZoneId": CLOUDFRONT_ZONE_ID
                    }
                }
            },
            "AliasRecordIpv6": {
                "Type": "AWS::Route53::RecordSet",
                "Properties": {
                    "HostedZoneId": hosted_zone_id,
                    "Name": format!("{domain}."),
                    "Type": "AAAA",
                    "AliasTarget": {
                        "DNSName": { "Fn::GetAtt": ["Distribution", "DomainName"] },
                        "HostedZoneId": CLOUDFRONT_ZONE_ID
                    }
                }
            },

            // ---- CloudWatch alarms (constructs/cdn-distribution.ts) ----
            "CloudFront5xxAlarm": {
                "Type": "AWS::CloudWatch::Alarm",
                "Properties": {
                    "AlarmName": { "Fn::Sub": "${AWS::StackName}-cloudfront-5xx-errors" },
                    "AlarmDescription": alarm_5xx_desc,
                    "Namespace": "AWS/CloudFront",
                    "MetricName": "5xxErrorRate",
                    "Statistic": "Average",
                    "Period": 300,
                    "EvaluationPeriods": 3,
                    "Threshold": 1,
                    "ComparisonOperator": "GreaterThanThreshold",
                    "TreatMissingData": "notBreaching",
                    "Dimensions": [
                        { "Name": "DistributionId", "Value": { "Ref": "Distribution" } },
                        { "Name": "Region", "Value": "Global" }
                    ]
                }
            },
            "CloudFront4xxAlarm": {
                "Type": "AWS::CloudWatch::Alarm",
                "Properties": {
                    "AlarmName": { "Fn::Sub": "${AWS::StackName}-cloudfront-4xx-errors" },
                    "AlarmDescription": alarm_4xx_desc,
                    "Namespace": "AWS/CloudFront",
                    "MetricName": "4xxErrorRate",
                    "Statistic": "Average",
                    "Period": 300,
                    "EvaluationPeriods": 3,
                    "Threshold": 5,
                    "ComparisonOperator": "GreaterThanThreshold",
                    "TreatMissingData": "notBreaching",
                    "Dimensions": [
                        { "Name": "DistributionId", "Value": { "Ref": "Distribution" } },
                        { "Name": "Region", "Value": "Global" }
                    ]
                }
            }
        },

        // Same output keys AND export names as the CDK stack, so the deploy
        // pipeline (and anything else consuming exports) is agnostic.
        "Outputs": {
            "SiteBucketNameOutput": {
                "Description": "Site bucket name",
                "Value": { "Ref": "SiteBucket" },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-SiteBucketName" } }
            },
            "DistributionIdOutput": {
                "Description": "CloudFront distribution id",
                "Value": { "Ref": "Distribution" },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-DistributionId" } }
            },
            "DistributionDomainOutput": {
                "Description": "CloudFront distribution domain",
                "Value": { "Fn::GetAtt": ["Distribution", "DomainName"] },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-DistributionDomain" } }
            },
            "SiteUrlOutput": {
                "Description": "Site URL",
                "Value": format!("https://{domain}"),
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-SiteUrl" } }
            }
        }
    })
}
