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
        "connect-src 'self' https://cognito-idp.us-east-1.amazonaws.com",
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
    /// Site distribution id — wires the edge row of the dashboard.
    pub distribution_id: Option<String>,
}

/// Synthesize the standalone auth stack (bootstrapped locally, once).
pub fn auth_stack(a: &AuthParams) -> Value {
    let domain = &a.site_domain;
    // Dashboard body is a JSON *string* in CloudFormation.
    let lambda_dims = json!(["AWS/Lambda", "Invocations", "FunctionName", { "Fn": "ref-token-handler" }]);
    let _ = lambda_dims; // (dimension arrays are inlined below with the literal name)
    let fname = "AfterdarkAuthStack-token-handler";
    let mut widgets = vec![
        json!({ "type": "text", "width": 24, "height": 2, "properties": { "markdown": "# The Afterdark — live-table observability\nAuth today; the sheet API + WebSocket rows land with the next build phase." } }),
        json!({ "type": "metric", "width": 8, "height": 6, "properties": { "title": "Auth: invocations", "region": "us-east-1", "stat": "Sum", "period": 300, "metrics": [["AWS/Lambda", "Invocations", "FunctionName", fname]] } }),
        json!({ "type": "metric", "width": 8, "height": 6, "properties": { "title": "Auth: errors + throttles", "region": "us-east-1", "stat": "Sum", "period": 300, "metrics": [["AWS/Lambda", "Errors", "FunctionName", fname], ["AWS/Lambda", "Throttles", "FunctionName", fname]] } }),
        json!({ "type": "metric", "width": 8, "height": 6, "properties": { "title": "Auth: duration p95", "region": "us-east-1", "stat": "p95", "period": 300, "metrics": [["AWS/Lambda", "Duration", "FunctionName", fname]] } }),
    ];
    if let Some(dist) = &a.distribution_id {
        widgets.push(json!({ "type": "metric", "width": 12, "height": 6, "properties": { "title": "Edge: requests", "region": "us-east-1", "stat": "Sum", "period": 300, "metrics": [["AWS/CloudFront", "Requests", "DistributionId", dist, "Region", "Global"]] } }));
        widgets.push(json!({ "type": "metric", "width": 12, "height": 6, "properties": { "title": "Edge: error rates (%)", "region": "us-east-1", "stat": "Average", "period": 300, "metrics": [["AWS/CloudFront", "4xxErrorRate", "DistributionId", dist, "Region", "Global"], ["AWS/CloudFront", "5xxErrorRate", "DistributionId", dist, "Region", "Global"]] } }));
    }
    widgets.push(json!({ "type": "text", "width": 24, "height": 2, "properties": { "markdown": "## WebSocket (reserved)\nConnectCount · MessageCount · IntegrationLatency — wired when the live-stats build lands." } }));
    let dashboard_body = serde_json::to_string(&json!({ "widgets": widgets })).expect("dashboard json");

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
                    // NB: WebAuthn RP config is applied via SetUserPoolMfaConfig in
                    // the auth subcommand — the CFN UserPool properties for it are
                    // silently dropped (verified live: WebAuthnRP stayed null).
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
                    // USER_PASSWORD_AUTH included: v0.22 auth.js loginWithPassword uses it
                    // directly (no USER_AUTH fallback); TLS + Cognito lockout apply.
                    "ExplicitAuthFlows": ["ALLOW_USER_AUTH", "ALLOW_USER_SRP_AUTH", "ALLOW_USER_PASSWORD_AUTH", "ALLOW_REFRESH_TOKEN_AUTH"],
                    "AllowedOAuthFlowsUserPoolClient": true,
                    "AllowedOAuthFlows": ["code"],
                    "AllowedOAuthScopes": ["email", "openid", "profile", "aws.cognito.signin.user.admin"],
                    // The signin.user.admin scope lets a signed-in user call
                    // UpdateUserAttributes on themselves; without this list
                    // a player could rewrite custom:characterSlug and pass
                    // the API's ownership gate. No explicit ReadAttributes:
                    // a hand list that misses the slug drops it from every
                    // id_token.
                    "WriteAttributes": ["email"],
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
                    "ManagedPolicyArns": [
                        "arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole",
                        "arn:aws:iam::aws:policy/AWSXRayDaemonWriteAccess"
                    ],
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
                    "TracingConfig": { "Mode": "Active" },
                    "Environment": { "Variables": {
                        "COGNITO_CLIENT_ID": { "Ref": "UserPoolClient" },
                        "COGNITO_USER_POOL_ID": { "Ref": "UserPool" },
                        // The library DEFAULTS to us-west-2 when unset; without
                        // this, JWKS fetches 404 and direct (password/passkey)
                        // login dies at session persist. Cost: one evening.
                        "COGNITO_REGION": { "Ref": "AWS::Region" },
                        "COGNITO_DOMAIN": format!("{}.auth.us-east-1.amazoncognito.com", a.cognito_domain_prefix),
                        "SESSION_SECRET": { "Fn::Sub": "{{resolve:secretsmanager:${SessionSecret}}}" },
                        "SESSION_BACKEND": "dynamodb",
                        "DYNAMODB_TABLE": { "Ref": "SessionsTable" },
                        "SESSION_HTTPS_ONLY": "true",
                        "FRONTEND_URL": format!("https://{domain}"),
                        // No COOKIE_DOMAIN: the handler and the site share one
                        // host behind one distribution, so the session cookie
                        // is the host-locked __Host-l42_session (l42 v0.23),
                        // which no sibling subdomain can plant or read.
                        // The plain cookie is not read once the host-locked one
                        // is in use (SESSION_COOKIE_ACCEPT_LEGACY stays unset),
                        // so the first `deploy auth` of v0.23 signs everyone out
                        // once. Seven players; one re-login is cheaper than a
                        // migration window that can be tossed into.
                        "AUTH_PATH_PREFIX": "/auth",
                        // Without RUST_LOG the lambda-mode EnvFilter is empty
                        // and the handler's JSON logs are silenced.
                        "RUST_LOG": "info"
                    }}
                }
            },
            "TableDashboard": {
                "Type": "AWS::CloudWatch::Dashboard",
                "Properties": {
                    "DashboardName": "Afterdark-Table",
                    "DashboardBody": dashboard_body
                }
            },
            "AuthEventsQuery": {
                "Type": "AWS::Logs::QueryDefinition",
                "Properties": {
                    "Name": "afterdark/auth-events (OCSF)",
                    "LogGroupNames": [{ "Fn::Sub": "/aws/lambda/${TokenHandler}" }],
                    "QueryString": "fields @timestamp, fields.activity_name, fields.status, fields.actor.user.email_addr, @message | filter target = 'ocsf' | sort @timestamp desc | limit 100"
                }
            },
            "HandlerErrorsQuery": {
                "Type": "AWS::Logs::QueryDefinition",
                "Properties": {
                    "Name": "afterdark/handler-errors",
                    "LogGroupNames": [{ "Fn::Sub": "/aws/lambda/${TokenHandler}" }],
                    "QueryString": "fields @timestamp, level, fields.message, @message | filter level = 'ERROR' or level = 'WARN' | sort @timestamp desc | limit 100"
                }
            },
            "HandlerLatencyQuery": {
                "Type": "AWS::Logs::QueryDefinition",
                "Properties": {
                    "Name": "afterdark/handler-latency",
                    "LogGroupNames": [{ "Fn::Sub": "/aws/lambda/${TokenHandler}" }],
                    "QueryString": "filter @type = 'REPORT' | stats avg(@duration), pct(@duration, 95), max(@duration), count(*) by bin(5m)"
                }
            },
            "ColdStartsQuery": {
                "Type": "AWS::Logs::QueryDefinition",
                "Properties": {
                    "Name": "afterdark/cold-starts",
                    "LogGroupNames": [{ "Fn::Sub": "/aws/lambda/${TokenHandler}" }],
                    "QueryString": "filter @type = 'REPORT' and ispresent(@initDuration) | stats count(*) as coldStarts, avg(@initDuration), max(@initDuration) by bin(1h)"
                }
            },
            "TokenHandlerErrorsAlarm": {
                "Type": "AWS::CloudWatch::Alarm",
                "Properties": {
                    "AlarmName": { "Fn::Sub": "${AWS::StackName}-token-handler-errors" },
                    "AlarmDescription": "Token handler Lambda errors — auth is down or misconfigured",
                    "Namespace": "AWS/Lambda",
                    "MetricName": "Errors",
                    "Statistic": "Sum",
                    "Period": 300,
                    "EvaluationPeriods": 1,
                    "Threshold": 1,
                    "ComparisonOperator": "GreaterThanOrEqualToThreshold",
                    "TreatMissingData": "notBreaching",
                    "Dimensions": [{ "Name": "FunctionName", "Value": { "Ref": "TokenHandler" } }]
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
            },
            // SECURITY NOTE: Principal "*" here is deliberate and canonical -
            // both grants are condition-scoped to Function-URL invocation of a
            // public login endpoint (fronted by CloudFront). This is byte-for-
            // byte what CDK emits for authType NONE URLs; without the second
            // grant the URL 403s.
            "TokenHandlerInvokePermission": {
                "Type": "AWS::Lambda::Permission",
                "Properties": {
                    "FunctionName": { "Fn::GetAtt": ["TokenHandler", "Arn"] },
                    "Action": "lambda:InvokeFunction",
                    "Principal": "*",
                    "InvokedViaFunctionUrl": true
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
/// Append a Function-URL origin + a CacheBehavior for `path_pattern` to a
/// site template. Appends (never replaces) so /auth/* and /api/* coexist.
/// Managed policies: CachingDisabled + AllViewerExceptHostHeader.
pub fn add_edge_route(tpl: &mut Value, origin_id: &str, function_url_domain: &str, path_pattern: &str) {
    let dist = tpl["Resources"]["Distribution"]["Properties"]["DistributionConfig"]
        .as_object_mut()
        .expect("distribution config");
    dist["Origins"].as_array_mut().expect("origins").push(json!({
        "Id": origin_id,
        "DomainName": function_url_domain,
        "CustomOriginConfig": { "OriginProtocolPolicy": "https-only", "OriginSSLProtocols": ["TLSv1.2"] }
    }));
    let behavior = json!({
        "PathPattern": path_pattern,
        "TargetOriginId": origin_id,
        "ViewerProtocolPolicy": "https-only",
        "AllowedMethods": ["GET", "HEAD", "OPTIONS", "PUT", "POST", "PATCH", "DELETE"],
        "CachedMethods": ["GET", "HEAD"],
        "Compress": true,
        "CachePolicyId": "4135ea2d-6df8-44a3-9df3-4b5a84be39ad",
        "OriginRequestPolicyId": "b689b0a8-53d0-40ab-baf2-68738e2966ac"
    });
    dist.entry("CacheBehaviors")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .expect("cache behaviors")
        .push(behavior);
}

pub fn add_auth_routing(tpl: &mut Value, function_url_domain: &str) {
    add_edge_route(tpl, "token-handler", function_url_domain, "/auth/*");
}

pub fn add_api_routing(tpl: &mut Value, function_url_domain: &str) {
    add_edge_route(tpl, "api-handler", function_url_domain, "/api/*");
}

/// Parameters for the ONE-TIME, locally-bootstrapped API stack (state table +
/// live-table Lambda). Like auth, all creates stay control-plane; CI only
/// updates the Lambda's code.
pub struct ApiParams {
    pub lambda_s3_bucket: String,
    pub lambda_s3_key: String,
    /// From the auth stack — the API validates id_tokens against these.
    pub pool_id: String,
    pub client_id: String,
}

/// Synthesize the standalone API stack (bootstrapped locally, once).
pub fn api_stack(a: &ApiParams) -> Value {
    json!({
        "AWSTemplateFormatVersion": "2010-09-09",
        "Description": "Afterdark live-table API: character-state table + Rust Lambda (synthesized by crates/deploy; bootstrapped locally)",
        "Resources": {
            "StateTable": {
                "Type": "AWS::DynamoDB::Table",
                "DeletionPolicy": "Retain",
                "UpdateReplacePolicy": "Retain",
                "Properties": {
                    "TableName": { "Fn::Sub": "${AWS::StackName}-character-state" },
                    "BillingMode": "PAY_PER_REQUEST",
                    "AttributeDefinitions": [{ "AttributeName": "slug", "AttributeType": "S" }],
                    "KeySchema": [{ "AttributeName": "slug", "KeyType": "HASH" }],
                    "PointInTimeRecoverySpecification": { "PointInTimeRecoveryEnabled": true }
                }
            },
            "ApiRole": {
                "Type": "AWS::IAM::Role",
                "Properties": {
                    "RoleName": { "Fn::Sub": "${AWS::StackName}-api" },
                    "AssumeRolePolicyDocument": {
                        "Version": "2012-10-17",
                        "Statement": [{ "Effect": "Allow", "Principal": { "Service": "lambda.amazonaws.com" }, "Action": "sts:AssumeRole" }]
                    },
                    "ManagedPolicyArns": [
                        "arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole",
                        "arn:aws:iam::aws:policy/AWSXRayDaemonWriteAccess"
                    ],
                    "Policies": [{
                        "PolicyName": "state",
                        "PolicyDocument": {
                            "Version": "2012-10-17",
                            "Statement": [{
                                "Effect": "Allow",
                                "Action": ["dynamodb:GetItem", "dynamodb:PutItem", "dynamodb:Scan"],
                                "Resource": { "Fn::GetAtt": ["StateTable", "Arn"] }
                            }]
                        }
                    }]
                }
            },
            "ApiHandler": {
                "Type": "AWS::Lambda::Function",
                "Properties": {
                    "FunctionName": { "Fn::Sub": "${AWS::StackName}-api" },
                    "Runtime": "provided.al2023",
                    "Architectures": ["arm64"],
                    "Handler": "bootstrap",
                    "MemorySize": 256,
                    "Timeout": 15,
                    "Role": { "Fn::GetAtt": ["ApiRole", "Arn"] },
                    "Code": { "S3Bucket": a.lambda_s3_bucket, "S3Key": a.lambda_s3_key },
                    "TracingConfig": { "Mode": "Active" },
                    "Environment": { "Variables": {
                        "DYNAMODB_TABLE": { "Ref": "StateTable" },
                        "COGNITO_USER_POOL_ID": a.pool_id,
                        "COGNITO_CLIENT_ID": a.client_id,
                        "RUST_LOG": "info"
                    }}
                }
            },
            "ApiUrl": {
                "Type": "AWS::Lambda::Url",
                "Properties": { "TargetFunctionArn": { "Fn::GetAtt": ["ApiHandler", "Arn"] }, "AuthType": "NONE" }
            },
            // NONE-auth Function URLs need BOTH grants (see the token handler).
            "ApiUrlPermission": {
                "Type": "AWS::Lambda::Permission",
                "Properties": {
                    "FunctionName": { "Fn::GetAtt": ["ApiHandler", "Arn"] },
                    "Action": "lambda:InvokeFunctionUrl", "Principal": "*", "FunctionUrlAuthType": "NONE"
                }
            },
            "ApiInvokePermission": {
                "Type": "AWS::Lambda::Permission",
                "Properties": {
                    "FunctionName": { "Fn::GetAtt": ["ApiHandler", "Arn"] },
                    "Action": "lambda:InvokeFunction", "Principal": "*", "InvokedViaFunctionUrl": true
                }
            },
            "ApiErrorsAlarm": {
                "Type": "AWS::CloudWatch::Alarm",
                "Properties": {
                    "AlarmName": { "Fn::Sub": "${AWS::StackName}-api-errors" },
                    "AlarmDescription": "Live-table API errors",
                    "Namespace": "AWS/Lambda", "MetricName": "Errors", "Statistic": "Sum",
                    "Period": 300, "EvaluationPeriods": 1, "Threshold": 1,
                    "ComparisonOperator": "GreaterThanOrEqualToThreshold", "TreatMissingData": "notBreaching",
                    "Dimensions": [{ "Name": "FunctionName", "Value": { "Ref": "ApiHandler" } }]
                }
            }
        },
        "Outputs": {
            "FunctionUrlDomainOutput": {
                "Description": "API Function URL host (for the CloudFront origin)",
                "Value": { "Fn::Select": [2, { "Fn::Split": ["/", { "Fn::GetAtt": ["ApiUrl", "FunctionUrl"] }] }] },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-FunctionUrlDomain" } }
            },
            "ApiHandlerNameOutput": {
                "Description": "API Lambda name (CI updates its code)",
                "Value": { "Ref": "ApiHandler" },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-ApiHandlerName" } }
            },
            "StateTableOutput": {
                "Description": "Character-state table name",
                "Value": { "Ref": "StateTable" },
                "Export": { "Name": { "Fn::Sub": "${AWS::StackName}-StateTable" } }
            }
        }
    })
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
                                // ListBucket lets S3 answer a missing key with a REAL
                                // 404 (not 403), so the distribution's error page only
                                // fires on 404 and Lambda 403s reach the browser
                                // honestly instead of masquerading as the dark page.
                                "Action": ["s3:GetObject", "s3:ListBucket"],
                                "Resource": [
                                    { "Fn::GetAtt": ["SiteBucket", "Arn"] },
                                    { "Fn::Sub": "${SiteBucket.Arn}/*" }
                                ],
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
                        // 404-only, and a SHORT error TTL: custom error responses are
                        // distribution-wide, so they also rewrite Lambda (/auth/*,
                        // /api/*) errors. The old 403->404 mapping disguised token-
                        // handler 403s as the dark page, and the 300s TTL served the
                        // disguise from cache — a two-layer debugging trap.
                        "CustomErrorResponses": [
                            {
                                "ErrorCode": 404,
                                "ResponseCode": 404,
                                "ResponsePagePath": "/404.html",
                                "ErrorCachingMinTTL": 10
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

/// The Discord bot stack: one Lambda + Function URL, nothing else. Discord's
/// ed25519 signature check is the auth (verified in-handler); the public key
/// arrives as an env var. Bootstrapped locally like every identity-adjacent
/// stack; CI's future delta is UpdateFunctionCode only.
pub struct BotParams {
    pub lambda_s3_bucket: String,
    pub lambda_s3_key: String,
    /// The Discord application's public key (hex, from the developer portal).
    pub discord_public_key: String,
    /// Comma-separated Discord user ids the flumph draws for outside the
    /// party's own server (the DM). Inside it, everyone may ask.
    pub conjure_allow: String,
    /// The party's Discord server id: /loot writes are refused elsewhere.
    pub party_guild: String,
    /// The live table (the API stack's StateTableOutput): /loot and
    /// /darkness read it, /loot writes it.
    pub state_table: String,
}

/// The bot stack's secrets travel as NoEcho PARAMETERS, not template text:
/// GetTemplate and the console show `****`, and an update may keep the
/// previous value (UsePreviousValue) when the operator's env has none.
pub const BOT_OPENAI_PARAM: &str = "OpenAiApiKey";
pub const BOT_INTERNAL_TOKEN_PARAM: &str = "InternalToken";

pub fn bot_stack(b: &BotParams) -> Value {
    json!({
        "AWSTemplateFormatVersion": "2010-09-09",
        "Description": "Afterdark Discord bot (flumph): interactions-endpoint Lambda (synthesized by crates/deploy; bootstrapped locally)",
        "Parameters": {
            BOT_OPENAI_PARAM: {
                "Type": "String", "NoEcho": true, "Default": "",
                "Description": "OpenAI key for /conjure (empty = /conjure dark)"
            },
            BOT_INTERNAL_TOKEN_PARAM: {
                "Type": "String", "NoEcho": true,
                "Description": "Shared secret gating the self-invoked worker legs"
            }
        },
        "Resources": {
            "BotRole": {
                "Type": "AWS::IAM::Role",
                "Properties": {
                    "RoleName": { "Fn::Sub": "${AWS::StackName}-bot" },
                    "AssumeRolePolicyDocument": {
                        "Version": "2012-10-17",
                        "Statement": [{ "Effect": "Allow", "Principal": { "Service": "lambda.amazonaws.com" }, "Action": "sts:AssumeRole" }]
                    },
                    "ManagedPolicyArns": ["arn:aws:iam::aws:policy/service-role/AWSLambdaBasicExecutionRole"],
                    // /loot writes the party stash straight to the live table
                    // with the same shared rules + version lock as the API.
                    // The table also holds every character sheet; the role is
                    // scoped by partition key so a bot bug cannot touch them:
                    // the stash and the clock are readable, only the stash
                    // is writable.
                    "Policies": [{
                        "PolicyName": "treasury",
                        "PolicyDocument": {
                            "Version": "2012-10-17",
                            "Statement": [{
                                "Effect": "Allow",
                                "Action": "dynamodb:GetItem",
                                "Resource": { "Fn::Sub": format!("arn:aws:dynamodb:${{AWS::Region}}:${{AWS::AccountId}}:table/{}", b.state_table) },
                                "Condition": { "ForAllValues:StringEquals": { "dynamodb:LeadingKeys": ["treasury", "darkness"] } }
                            },
                            {
                                "Effect": "Allow",
                                "Action": "dynamodb:PutItem",
                                "Resource": { "Fn::Sub": format!("arn:aws:dynamodb:${{AWS::Region}}:${{AWS::AccountId}}:table/{}", b.state_table) },
                                "Condition": { "ForAllValues:StringEquals": { "dynamodb:LeadingKeys": ["treasury"] } }
                            },
                            // The paint pot: one running total of what
                            // the bot's pictures have cost, raised in place
                            // under the key budget-pot.
                            {
                                "Effect": "Allow",
                                "Action": "dynamodb:UpdateItem",
                                "Resource": { "Fn::Sub": format!("arn:aws:dynamodb:${{AWS::Region}}:${{AWS::AccountId}}:table/{}", b.state_table) },
                                "Condition": { "ForAllValues:StringLike": { "dynamodb:LeadingKeys": ["budget-*"] } }
                            },
                            // /conjure: defer -> self-invoke the worker leg.
                            {
                                "Effect": "Allow",
                                "Action": "lambda:InvokeFunction",
                                "Resource": { "Fn::Sub": "arn:aws:lambda:${AWS::Region}:${AWS::AccountId}:function:${AWS::StackName}-flumph" }
                            },
                            // /conjure: archive dreams under conjured/ (the
                            // site sync never deletes that prefix).
                            {
                                "Effect": "Allow",
                                "Action": ["s3:PutObject", "s3:GetObject", "s3:DeleteObject"],
                                "Resource": format!("arn:aws:s3:::{}/conjured/*", b.lambda_s3_bucket)
                            }]
                        }
                    }]
                }
            },
            "BotHandler": {
                "Type": "AWS::Lambda::Function",
                "Properties": {
                    "FunctionName": { "Fn::Sub": "${AWS::StackName}-flumph" },
                    "Runtime": "provided.al2023",
                    "Architectures": ["arm64"],
                    "Handler": "bootstrap",
                    "MemorySize": 256,
                    // The conjure worker bounds its own HTTP at 100 s and
                    // must still get to its failure PATCH.
                    "Timeout": 180,
                    "Role": { "Fn::GetAtt": ["BotRole", "Arn"] },
                    "Code": { "S3Bucket": b.lambda_s3_bucket, "S3Key": b.lambda_s3_key },
                    "Environment": { "Variables": {
                        "DISCORD_PUBLIC_KEY": b.discord_public_key,
                        "STATE_TABLE": b.state_table,
                        "OPENAI_API_KEY": { "Ref": BOT_OPENAI_PARAM },
                        "INTERNAL_TOKEN": { "Ref": BOT_INTERNAL_TOKEN_PARAM },
                        "CONJURE_ALLOW": b.conjure_allow,
                        "PARTY_GUILD": b.party_guild,
                        "SITE_BUCKET": b.lambda_s3_bucket,
                        // Components V2 cards in guild context. The switch
                        // used to be set by hand on the function, and every
                        // bootstrap silently dropped it; the template is the
                        // only place an env var survives.
                        "FLUMPH_RICH_EMBEDS": "1",
                        "RUST_LOG": "info"
                    }}
                }
            },
            // The worker leg is an async self-invoke; without this, a worker
            // that dies at the timeout is retried twice more by Lambda, each
            // a paid image generation the channel never sees.
            "BotInvokeConfig": {
                "Type": "AWS::Lambda::EventInvokeConfig",
                "Properties": {
                    "FunctionName": { "Ref": "BotHandler" },
                    "Qualifier": "$LATEST",
                    "MaximumRetryAttempts": 0,
                    "MaximumEventAgeInSeconds": 900
                }
            },
            "BotUrl": {
                "Type": "AWS::Lambda::Url",
                "Properties": { "TargetFunctionArn": { "Fn::GetAtt": ["BotHandler", "Arn"] }, "AuthType": "NONE" }
            },
            "BotUrlPermission": {
                "Type": "AWS::Lambda::Permission",
                "Properties": {
                    "FunctionName": { "Fn::GetAtt": ["BotHandler", "Arn"] },
                    "Action": "lambda:InvokeFunctionUrl", "Principal": "*", "FunctionUrlAuthType": "NONE"
                }
            },
            "BotInvokePermission": {
                "Type": "AWS::Lambda::Permission",
                "Properties": {
                    "FunctionName": { "Fn::GetAtt": ["BotHandler", "Arn"] },
                    "Action": "lambda:InvokeFunction", "Principal": "*", "InvokedViaFunctionUrl": true
                }
            },
            "BotErrorsAlarm": {
                "Type": "AWS::CloudWatch::Alarm",
                "Properties": {
                    "AlarmName": { "Fn::Sub": "${AWS::StackName}-errors" },
                    "AlarmDescription": "Discord bot errors",
                    "Namespace": "AWS/Lambda", "MetricName": "Errors", "Statistic": "Sum",
                    "Period": 300, "EvaluationPeriods": 1, "Threshold": 1,
                    "ComparisonOperator": "GreaterThanOrEqualToThreshold", "TreatMissingData": "notBreaching",
                    "Dimensions": [{ "Name": "FunctionName", "Value": { "Ref": "BotHandler" } }]
                }
            }
        },
        "Outputs": {
            "InteractionsUrlOutput": {
                "Description": "Paste this as the Interactions Endpoint URL in the Discord developer portal",
                "Value": { "Fn::GetAtt": ["BotUrl", "FunctionUrl"] }
            },
            "BotHandlerNameOutput": {
                "Description": "Bot Lambda name (future CI code updates)",
                "Value": { "Ref": "BotHandler" }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot() -> Value {
        bot_stack(&BotParams {
            lambda_s3_bucket: "b".into(), lambda_s3_key: "k".into(), discord_public_key: "pk".into(),
            conjure_allow: "1".into(), party_guild: "2".into(), state_table: "Api-state".into(),
        })
    }

    fn bot_statements() -> Vec<Value> {
        bot()["Resources"]["BotRole"]["Properties"]["Policies"][0]["PolicyDocument"]["Statement"]
            .as_array().unwrap().clone()
    }

    /// The bot shares the table with every character sheet. It may read the
    /// stash and the clock and write only the stash; every DynamoDB grant
    /// is pinned to those partition keys and to the table the API stack
    /// actually exported.
    #[test]
    fn bot_role_is_scoped_to_the_stash_and_the_clock() {
        let ddb: Vec<Value> = bot_statements().into_iter()
            .filter(|s| s["Action"].as_str().is_some_and(|a| a.starts_with("dynamodb:")))
            .collect();
        assert_eq!(ddb.len(), 3, "{ddb:?}");
        for s in &ddb {
            assert!(s["Resource"]["Fn::Sub"].as_str().unwrap().ends_with(":table/Api-state"));
            if s["Action"] == "dynamodb:UpdateItem" {
                // The wardrobe's daily counters, and only those keys.
                assert_eq!(s["Condition"]["ForAllValues:StringLike"]["dynamodb:LeadingKeys"], json!(["budget-*"]));
                assert!(s["Condition"].as_object().unwrap().len() == 1);
                continue;
            }
            let keys = &s["Condition"]["ForAllValues:StringEquals"]["dynamodb:LeadingKeys"];
            let keys: Vec<&str> = keys.as_array().expect("LeadingKeys").iter().filter_map(Value::as_str).collect();
            match s["Action"].as_str().unwrap() {
                "dynamodb:GetItem" => assert_eq!(keys, ["treasury", "darkness"]),
                "dynamodb:PutItem" => assert_eq!(keys, ["treasury"]),
                other => panic!("unexpected grant {other}"),
            }
        }
        assert_eq!(bot()["Resources"]["BotHandler"]["Properties"]["Environment"]["Variables"]["STATE_TABLE"], "Api-state");
    }

    /// Secrets never sit in the template body.
    #[test]
    fn bot_secrets_are_noecho_parameters() {
        let tpl = bot();
        for p in [BOT_OPENAI_PARAM, BOT_INTERNAL_TOKEN_PARAM] {
            assert_eq!(tpl["Parameters"][p]["NoEcho"], true, "{p}");
        }
        let env = &tpl["Resources"]["BotHandler"]["Properties"]["Environment"]["Variables"];
        assert_eq!(env["OPENAI_API_KEY"]["Ref"], BOT_OPENAI_PARAM);
        assert_eq!(env["INTERNAL_TOKEN"]["Ref"], BOT_INTERNAL_TOKEN_PARAM);
        let body = serde_json::to_string(&tpl).unwrap();
        assert!(!body.contains("sk-"), "no key-shaped text in the template");
    }

    /// A player must never be able to rewrite custom:characterSlug: the API
    /// trusts it as the ownership claim.
    #[test]
    fn players_cannot_write_their_character_slug() {
        let tpl = auth_stack(&AuthParams {
            lambda_s3_bucket: "b".into(), lambda_s3_key: "k".into(), cognito_domain_prefix: "p".into(),
            apex_domain: "example.com".into(), site_domain: "site.example.com".into(),
            gm_email: "gm@example.com".into(), distribution_id: None,
        });
        let client = &tpl["Resources"]["UserPoolClient"]["Properties"];
        let writable: Vec<&str> = client["WriteAttributes"].as_array().expect("WriteAttributes set")
            .iter().filter_map(Value::as_str).collect();
        assert_eq!(writable, ["email"]);
        assert!(client.get("ReadAttributes").is_none(), "an explicit ReadAttributes list would drop the slug claim");
    }

    /// forget deletes the archived image; the role has to allow it.
    #[test]
    fn bot_role_may_delete_conjured_objects() {
        let stmts = bot_statements();
        let s3 = stmts.iter().find(|s| s["Resource"].as_str().is_some_and(|r| r.ends_with("/conjured/*"))).unwrap();
        let actions: Vec<&str> = s3["Action"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(actions.contains(&"s3:DeleteObject"), "{actions:?}");
    }

    /// The async worker leg must not be retried by Lambda.
    #[test]
    fn bot_worker_is_never_retried() {
        let tpl = bot();
        let cfg = &tpl["Resources"]["BotInvokeConfig"]["Properties"];
        assert_eq!(cfg["MaximumRetryAttempts"], 0);
        assert_eq!(tpl["Resources"]["BotHandler"]["Properties"]["Environment"]["Variables"]["PARTY_GUILD"], "2");
        assert_eq!(tpl["Resources"]["BotHandler"]["Properties"]["Environment"]["Variables"]["FLUMPH_RICH_EMBEDS"], "1", "rich cards survive a bootstrap");
    }
}
