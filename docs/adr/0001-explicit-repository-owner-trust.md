# ADR-0001: Trust explicitly selected repository paths with libgit2

## Status

Accepted

## Context

Sounding is a local, read-only Git client. A user may have filesystem access to a repository
owned by another Windows account. libgit2's default owner validation rejects such a repository,
even when the user explicitly selected its containing folder for indexing. libgit2 exposes this
validation as a process-wide option rather than a per-repository option.

## Decision

The Git reader serializes repository opens. For one open of a canonical path supplied through an
explicit scan request or the local index, it temporarily disables libgit2 owner validation, opens
that path with `NO_SEARCH`, then restores validation before releasing the lock. A drop guard
restores validation on early return or unwinding. The repository remains read-only.

## Risks and controls

- libgit2 documents that disabling owner validation can expose code-execution vulnerabilities.
  The setting is disabled only around one serialized open, and only for an explicitly selected,
  canonical repository path; it is restored immediately afterward.
- Every Sounding repository open must go through `crates/git::open`; adding another libgit2 opener
  would invalidate the synchronization guarantee and requires revisiting this decision.
- The open path uses `NO_SEARCH`, preventing discovery from walking into a parent repository.
- This exception is scoped to `apps/sounding/crates/git`. It does not change Git configuration or
  trust settings for other applications.

## Expiry

Revisit if libgit2 adds per-path owner trust or if Sounding replaces libgit2.
