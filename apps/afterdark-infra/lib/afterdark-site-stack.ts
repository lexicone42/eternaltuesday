import * as cdk from 'aws-cdk-lib';
import * as route53 from 'aws-cdk-lib/aws-route53';
import * as acm from 'aws-cdk-lib/aws-certificatemanager';
import { Construct } from 'constructs';

import { SecureBucket } from './constructs/secure-bucket.js';
import { CdnDistribution } from './constructs/cdn-distribution.js';
import { DnsRecords } from './constructs/dns-records.js';

/**
 * Properties for the Afterdark teaser static site stack.
 * Requires domain configuration via CDK context.
 */
export interface AfterdarkSiteStackProps extends cdk.StackProps {
  /** The domain name for the site (e.g., ondergang.eternaltuesday.com) */
  domainName: string;
  /** The hosted zone domain for DNS (e.g., eternaltuesday.com) */
  hostedZoneDomain: string;
}

/**
 * Provisions all infrastructure for the static teaser site:
 * - S3 bucket for static content (all public access blocked)
 * - ACM certificate for HTTPS (us-east-1, for CloudFront)
 * - CloudFront distribution with OAC and OWASP security headers
 * - Route53 A/AAAA alias records
 */
export class AfterdarkSiteStack extends cdk.Stack {
  public readonly bucket: SecureBucket;
  public readonly distribution: CdnDistribution;
  public readonly siteBucketName: string;
  public readonly distributionId: string;
  public readonly distributionDomain: string;

  constructor(scope: Construct, id: string, props: AfterdarkSiteStackProps) {
    super(scope, id, props);

    const { domainName, hostedZoneDomain } = props;

    // Look up the existing hosted zone (eternaltuesday.com)
    const hostedZone = route53.HostedZone.fromLookup(this, 'HostedZone', {
      domainName: hostedZoneDomain,
    });

    // Secure S3 bucket (CDK-generated name -> afterdarksitestack-*)
    this.bucket = new SecureBucket(this, 'SiteBucket', {
      removalPolicy: cdk.RemovalPolicy.RETAIN,
      noncurrentVersionExpirationDays: 30,
    });

    // ACM certificate for HTTPS (must be in us-east-1 for CloudFront)
    const certificate = new acm.Certificate(this, 'Certificate', {
      domainName,
      validation: acm.CertificateValidation.fromDns(hostedZone),
    });

    // CloudFront distribution with security headers
    this.distribution = new CdnDistribution(this, 'Distribution', {
      originBucket: this.bucket.bucket,
      certificate,
      domainNames: [domainName],
    });

    // DNS records pointing to CloudFront
    new DnsRecords(this, 'DnsRecords', {
      hostedZone,
      distribution: this.distribution.distribution,
      domainName,
    });

    this.siteBucketName = this.bucket.bucket.bucketName;
    this.distributionId = this.distribution.distribution.distributionId;
    this.distributionDomain = this.distribution.distribution.distributionDomainName;

    new cdk.CfnOutput(this, 'SiteBucketNameOutput', {
      value: this.siteBucketName,
      description: 'S3 bucket name for teaser content deployment',
      exportName: `${id}-SiteBucketName`,
    });

    new cdk.CfnOutput(this, 'DistributionIdOutput', {
      value: this.distributionId,
      description: 'CloudFront distribution ID for cache invalidation',
      exportName: `${id}-DistributionId`,
    });

    new cdk.CfnOutput(this, 'DistributionDomainOutput', {
      value: this.distributionDomain,
      description: 'CloudFront distribution domain name',
      exportName: `${id}-DistributionDomain`,
    });

    new cdk.CfnOutput(this, 'SiteUrlOutput', {
      value: `https://${domainName}`,
      description: 'Full URL of the deployed teaser',
      exportName: `${id}-SiteUrl`,
    });
  }
}
