import * as cdk from 'aws-cdk-lib';
import { Construct } from 'constructs';

import { GithubOidc } from './constructs/github-oidc.js';

export interface GithubOidcStackProps extends cdk.StackProps {
  /** GitHub repository in format "owner/repo" */
  githubRepo: string;
}

/**
 * Provisions the GitHub OIDC deploy role for this repository.
 *
 * Deploy once (and again whenever permissions change):
 *
 *   cdk deploy EternaltuesdayOidcStack --context githubRepo=lexicone42/eternaltuesday
 *
 * Then add the output role ARN to GitHub repo secrets as AWS_DEPLOY_ROLE_ARN.
 *
 * Note: the account's GitHub OIDC *provider* already exists (shared) and is
 * imported by the GithubOidc construct — this stack only creates the role.
 */
export class GithubOidcStack extends cdk.Stack {
  public readonly deployRoleArn: string;

  constructor(scope: Construct, id: string, props: GithubOidcStackProps) {
    super(scope, id, props);

    const oidc = new GithubOidc(this, 'GithubOidc', {
      githubRepo: props.githubRepo,
      allowedBranches: ['main'],
    });

    this.deployRoleArn = oidc.deployRole.roleArn;

    new cdk.CfnOutput(this, 'DeployRoleArnOutput', {
      value: this.deployRoleArn,
      description: 'IAM role ARN for GitHub Actions. Add to repo secrets as AWS_DEPLOY_ROLE_ARN',
      exportName: `${id}-DeployRoleArn`,
    });
  }
}
