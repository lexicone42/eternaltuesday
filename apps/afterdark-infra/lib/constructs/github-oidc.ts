import * as cdk from 'aws-cdk-lib';
import * as iam from 'aws-cdk-lib/aws-iam';
import { Construct } from 'constructs';

/**
 * Properties for the GitHub OIDC deploy role.
 */
export interface GithubOidcProps {
  /** GitHub repository in format "owner/repo" */
  githubRepo: string;
  /** Branches allowed to deploy. Default: main only. */
  allowedBranches?: string[];
}

/**
 * A least-privilege IAM role that GitHub Actions in {githubRepo} can assume via
 * OIDC (no long-lived credentials), scoped to deploying THIS repo's static site.
 *
 * IMPORTANT: The AWS account already hosts a single GitHub OIDC *provider*
 * (`token.actions.githubusercontent.com`) created by another project. Only one
 * provider per URL is allowed per account, so this construct IMPORTS the
 * existing provider rather than creating it. The role name is namespaced to the
 * repo, so it never collides with other repos' deploy roles.
 *
 * Permissions are scoped to:
 * - CloudFormation for AfterdarkSiteStack / EternaltuesdayOidcStack / CDKToolkit
 * - The generated site bucket (afterdarksitestack-*) for content sync
 * - CloudFront / Route53 / ACM management for the static-site stack
 * - CDK bootstrap role assumption + asset publishing
 */
export class GithubOidc extends Construct {
  public readonly deployRole: iam.Role;

  constructor(scope: Construct, id: string, props: GithubOidcProps) {
    super(scope, id);

    const { githubRepo } = props;
    const account = cdk.Stack.of(this).account;
    const region = cdk.Stack.of(this).region;

    const providerArn = `arn:aws:iam::${account}:oidc-provider/token.actions.githubusercontent.com`;

    // Import the account's existing GitHub OIDC provider (do NOT recreate it).
    const provider = iam.OpenIdConnectProvider.fromOpenIdConnectProviderArn(
      this,
      'GithubProvider',
      providerArn
    );

    // Only jobs that run under the `production` environment may assume the
    // role. GitHub's deployment-branch policy on that environment (main
    // only) is what ties it to a branch; bare branch-ref and pull_request
    // subjects were trusted before and nothing legitimate used them.
    const subjectClaims = [`repo:${githubRepo}:environment:production`];

    this.deployRole = new iam.Role(this, 'DeployRole', {
      roleName: `github-actions-${githubRepo.replace('/', '-')}-deploy`,
      description: `Allows GitHub Actions in ${githubRepo} to deploy the static site`,
      assumedBy: new iam.FederatedPrincipal(
        providerArn,
        {
          StringEquals: {
            'token.actions.githubusercontent.com:aud': 'sts.amazonaws.com',
          },
          StringLike: {
            'token.actions.githubusercontent.com:sub': subjectClaims,
          },
        },
        'sts:AssumeRoleWithWebIdentity'
      ),
      maxSessionDuration: cdk.Duration.hours(1),
    });

    // --- CDK bootstrap: read version param, assume bootstrap roles, publish assets ---
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'SSMBootstrapAccess',
        actions: ['ssm:GetParameter'],
        resources: [`arn:aws:ssm:${region}:${account}:parameter/cdk-bootstrap/*`],
      })
    );

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'CDKBootstrapRoleAssume',
        actions: ['sts:AssumeRole'],
        resources: [`arn:aws:iam::${account}:role/cdk-*`],
      })
    );

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'IAMPassRole',
        actions: ['iam:PassRole'],
        resources: [`arn:aws:iam::${account}:role/cdk-*`],
      })
    );

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'CDKAssetPublishing',
        actions: ['s3:PutObject', 's3:GetObject', 's3:ListBucket', 's3:GetBucketLocation'],
        resources: [
          `arn:aws:s3:::cdk-*-assets-${account}-${region}`,
          `arn:aws:s3:::cdk-*-assets-${account}-${region}/*`,
        ],
      })
    );

    // --- CloudFormation for this project's stacks ---
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'CloudFormationAccess',
        actions: [
          'cloudformation:DescribeStacks',
          'cloudformation:DescribeStackEvents',
          'cloudformation:DescribeStackResource',
          'cloudformation:DescribeStackResources',
          'cloudformation:GetTemplate',
          'cloudformation:GetTemplateSummary',
          'cloudformation:CreateStack',
          'cloudformation:UpdateStack',
          'cloudformation:DeleteStack',
          'cloudformation:CreateChangeSet',
          'cloudformation:DescribeChangeSet',
          'cloudformation:ExecuteChangeSet',
          'cloudformation:DeleteChangeSet',
        ],
        resources: [
          `arn:aws:cloudformation:${region}:${account}:stack/AfterdarkSiteStack/*`,
          `arn:aws:cloudformation:${region}:${account}:stack/RustySiteStack/*`,
          `arn:aws:cloudformation:${region}:${account}:stack/EternaltuesdayOidcStack/*`,
          `arn:aws:cloudformation:${region}:${account}:stack/CDKToolkit/*`,
        ],
      })
    );

    // CDK needs DescribeStacks/GetTemplateSummary broadly to check existence.
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'CloudFormationDescribeAll',
        actions: ['cloudformation:DescribeStacks', 'cloudformation:GetTemplateSummary'],
        resources: ['*'],
      })
    );

    // --- Site bucket: content sync (aws s3 sync runs as this role in CI) ---
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'SiteBucketAccess',
        actions: [
          's3:PutObject',
          's3:DeleteObject',
          's3:GetObject',
          's3:ListBucket',
          's3:GetBucketLocation',
        ],
        resources: [
          'arn:aws:s3:::afterdarksitestack-*',
          'arn:aws:s3:::afterdarksitestack-*/*',
          'arn:aws:s3:::rustysitestack-*',
          'arn:aws:s3:::rustysitestack-*/*',
        ],
      })
    );

    // --- Site bucket + CloudFront + Route53 + ACM management (stack provisioning) ---
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'S3BucketManagement',
        actions: [
          's3:CreateBucket',
          's3:DeleteBucket',
          's3:PutBucketPolicy',
          's3:DeleteBucketPolicy',
          's3:PutBucketVersioning',
          's3:PutBucketPublicAccessBlock',
          's3:PutEncryptionConfiguration',
          's3:PutLifecycleConfiguration',
          's3:PutBucketOwnershipControls',
        ],
        resources: ['arn:aws:s3:::afterdarksitestack-*', 'arn:aws:s3:::rustysitestack-*'],
      })
    );

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'CloudFrontManagement',
        actions: [
          'cloudfront:CreateDistribution',
          'cloudfront:UpdateDistribution',
          'cloudfront:DeleteDistribution',
          'cloudfront:CreateInvalidation',
          'cloudfront:GetInvalidation',
          'cloudfront:CreateOriginAccessControl',
          'cloudfront:UpdateOriginAccessControl',
          'cloudfront:DeleteOriginAccessControl',
          'cloudfront:CreateResponseHeadersPolicy',
          'cloudfront:UpdateResponseHeadersPolicy',
          'cloudfront:DeleteResponseHeadersPolicy',
          'cloudfront:CreateCachePolicy',
          'cloudfront:UpdateCachePolicy',
          'cloudfront:DeleteCachePolicy',
          'cloudfront:CreateFunction',
          'cloudfront:UpdateFunction',
          'cloudfront:DeleteFunction',
          'cloudfront:PublishFunction',
          'cloudfront:DescribeFunction',
          'cloudfront:GetFunction',
          'cloudfront:ListTagsForResource',
          'cloudfront:TagResource',
          'cloudfront:UntagResource',
        ],
        resources: ['*'],
      })
    );

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'Route53Management',
        actions: ['route53:ChangeResourceRecordSets'],
        resources: ['arn:aws:route53:::hostedzone/*'],
      })
    );

    // Zone lookup for the Rust deploy crate (replaces CDK fromLookup).
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'Route53Lookup',
        actions: ['route53:ListHostedZonesByName', 'route53:ListHostedZones'],
        resources: ['*'],
      })
    );

    // CloudWatch alarms are stack resources; the direct-CloudFormation path
    // (crates/deploy) creates them with THIS role's permissions (the CDK path
    // used the bootstrap exec role instead). Scoped to this project's alarms.
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'CloudWatchAlarms',
        actions: [
          'cloudwatch:PutMetricAlarm',
          'cloudwatch:DeleteAlarms',
          'cloudwatch:DescribeAlarms',
        ],
        resources: [
          `arn:aws:cloudwatch:${region}:${account}:alarm:AfterdarkSiteStack-*`,
          `arn:aws:cloudwatch:${region}:${account}:alarm:RustySiteStack-*`,
        ],
      })
    );

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'ACMManagement',
        actions: [
          'acm:RequestCertificate',
          'acm:DeleteCertificate',
          'acm:AddTagsToCertificate',
        ],
        resources: [`arn:aws:acm:${region}:${account}:certificate/*`],
      })
    );

    // --- Auth: steady-state ONLY. The auth stack (Cognito, IAM, DynamoDB,
    // secret, the Lambda itself) is bootstrapped locally under a human's
    // credentials; CI may only refresh the token handler's CODE.
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'TokenHandlerCodeUpdate',
        actions: ['lambda:UpdateFunctionCode', 'lambda:GetFunction', 'lambda:GetFunctionConfiguration'],
        resources: [
          `arn:aws:lambda:${region}:${account}:function:AfterdarkAuthStack-token-handler`,
          `arn:aws:lambda:${region}:${account}:function:AfterdarkApiStack-api`,
          // The Discord bot: same rule, code only. Its stack, public key and
          // secrets stay a human's job; slash-command registration stays
          // Discord's.
          `arn:aws:lambda:${region}:${account}:function:AfterdarkBotStack-flumph`,
        ],
      })
    );

    // --- Read-only verification (diff, describe) ---
    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        sid: 'ReadOnlyVerification',
        actions: [
          's3:GetBucketPolicy',
          's3:GetBucketVersioning',
          's3:GetEncryptionConfiguration',
          's3:GetBucketPublicAccessBlock',
          's3:GetBucketOwnershipControls',
          's3:GetLifecycleConfiguration',
          'cloudfront:GetDistribution',
          'cloudfront:GetDistributionConfig',
          'cloudfront:ListDistributions',
          'cloudfront:GetOriginAccessControl',
          'cloudfront:GetResponseHeadersPolicy',
          'cloudfront:GetCachePolicy',
          'route53:GetHostedZone',
          'route53:ListResourceRecordSets',
          'route53:GetChange',
          'acm:DescribeCertificate',
          'acm:ListCertificates',
        ],
        resources: ['*'],
      })
    );
  }
}
