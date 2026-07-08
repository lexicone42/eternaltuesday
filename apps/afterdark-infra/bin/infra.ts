#!/usr/bin/env npx tsx

import * as cdk from 'aws-cdk-lib';
import { AfterdarkSiteStack } from '../lib/afterdark-site-stack.js';
import { GithubOidcStack } from '../lib/github-oidc-stack.js';

const app = new cdk.App();

// Configuration from CDK context / env
const domainName = app.node.tryGetContext('domainName') ?? 'ondergang.eternaltuesday.com';
const hostedZoneDomain = app.node.tryGetContext('hostedZoneDomain') ?? 'eternaltuesday.com';
const githubRepo = app.node.tryGetContext('githubRepo');

// CloudFront ACM certificates must live in us-east-1.
const env = {
  account: process.env.CDK_DEFAULT_ACCOUNT,
  region: 'us-east-1',
};

/**
 * GitHub OIDC deploy role. Deploy first (and when permissions change):
 *   cdk deploy EternaltuesdayOidcStack --context githubRepo=lexicone42/eternaltuesday
 */
if (githubRepo) {
  new GithubOidcStack(app, 'EternaltuesdayOidcStack', {
    env,
    githubRepo,
    description: 'GitHub OIDC deploy role for lexicone42/eternaltuesday',
  });
}

/**
 * The teaser static site:
 *   cdk deploy AfterdarkSiteStack \
 *     --context domainName=ondergang.eternaltuesday.com \
 *     --context hostedZoneDomain=eternaltuesday.com
 */
new AfterdarkSiteStack(app, 'AfterdarkSiteStack', {
  env,
  domainName,
  hostedZoneDomain,
  description: 'The Afterdark teaser: S3 + CloudFront + Route53 + ACM',
});

/**
 * The Rust-built twin (site-gen spike). Same constructs, same content source,
 * different generator:
 *   cdk deploy RustySiteStack --context rustyDomainName=rusty.eternaltuesday.com
 */
const rustyDomainName = app.node.tryGetContext('rustyDomainName') ?? 'rusty.eternaltuesday.com';
new AfterdarkSiteStack(app, 'RustySiteStack', {
  env,
  domainName: rustyDomainName,
  hostedZoneDomain,
  description: 'The Afterdark, forged in Rust: S3 + CloudFront + Route53 + ACM',
});

app.synth();
