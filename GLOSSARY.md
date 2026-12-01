# Strata

Strata is a backend service that indexes and searches the documents of many organisations in one system.

## Language

**Tenant**:
An organisation whose documents Strata keeps. It is a group of several people, and it is the boundary that no data crosses.
_Avoid_: Customer, organisation, workspace, company

**Account**:
The identity of one person, or of one client of a product, inside exactly one tenant. A person who works with two tenants has one account in each.
_Avoid_: User, member, login

**Trusted issuer**:
An identity provider that an operator registered in Strata. Strata accepts only the access tokens of trusted issuers.
_Avoid_: Auth server, IdP, token provider

**Issuer binding**:
The link from one tenant value of one trusted issuer to one tenant. A trusted issuer can name only the tenants that it has a binding for.
_Avoid_: Tenant mapping, issuer tenant

**Tenant value**:
The value that a trusted issuer puts in a token to name a tenant. It is the issuer's own value, not a Strata identifier.
_Avoid_: Tenant ID, org claim

**Subject**:
The value that a trusted issuer puts in a token to name one account. An account is one subject of one issuer in one tenant.
_Avoid_: User ID, username

**Document**:
One item that an account keeps in Strata. It has one or more revisions.
_Avoid_: File, record, item

**Revision**:
One version of a document, with one original file. A newer revision replaces an older one in search.
_Avoid_: Version, upload, copy

**Current revision**:
The revision of a document that a search uses. It is the newest revision that became ready.
_Avoid_: Latest version, active revision, head

**Public status**:
The status of a revision that Strata shows to a client. It is one of `uploading`, `processing`, `ready`, `failed` and `superseded`, and it is separate from the internal states.
_Avoid_: State, job status, processing state

**Final status**:
A public status that does not change, except from `ready` to `superseded`. `ready`, `failed` and `superseded` are final.
_Avoid_: Terminal state, done, complete

**Location**:
One page, section, sheet or slide of a revision. A search points to a location, so a reader can open it.
_Avoid_: Text part, chunk, position

**Section**:
A location of a DOCX or CSV file. A section of a DOCX file starts at a heading of level 1. A file with no such heading is one section.
_Avoid_: Chapter, page (of a DOCX file)

**Search hit**:
One location of a current revision whose text matches a search. A document with matches on five pages gives five search hits.
_Avoid_: Result, match, document result

**Snippet**:
A short piece of the text of a search hit, around the words that match. It marks each matched word.
_Avoid_: Excerpt, highlight, preview

**Principal**:
The actor of an action. It is an account, or a job that Strata runs for one tenant.
_Avoid_: Subject, caller, actor

**Action**:
One operation that a principal requests, for example a search or an upload.
_Avoid_: Permission, operation, verb

**Authorized scope**:
The set of documents and other data that a principal can reach with one action. A search reads only inside this set.
_Avoid_: Filter, visibility, access list

**Design ceiling**:
The peak load that one deployment of Strata must be able to serve. It is a test target, not a forecast.
_Avoid_: Capacity, limit, forecast

**Concurrent account**:
An account that sends requests in the peak period. It is not the same as an active account: "active" is the status of an account.
_Avoid_: Active user, online user, session

**Job**:
One unit of work that a worker does later for one tenant, for example the processing of an uploaded revision.
_Avoid_: Task, message, event

**Parked job**:
A job that stopped and waits for an operator. A job becomes parked after its last failed attempt, or when its tenant is not active.
_Avoid_: Dead letter, failed job

**Signed URL**:
A URL that gives access to one file, for one operation, for a short time. A client gets it from the API after the API permits the action.
_Avoid_: Link, token, presigned link

**Extraction process**:
A separate process in a sandbox that reads one file of a revision and returns its text and structure. It has no credentials and no network.
_Avoid_: Parser, extractor service, converter

**Proved core**:
The pure Rust functions that Lean proves correct on their translated code. Code outside it is tested.
_Avoid_: Verified code, formal core

**Proved**:
A theorem that passes all checks of ADR 0007 in CI. A theorem that fails one check, or code that only has tests, is not proved.
_Avoid_: Verified, formally checked
