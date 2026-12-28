<!--
SPDX-FileCopyrightText: 2026 Kevin Monaghan
SPDX-License-Identifier: MIT-0
-->

# Observing an additional account action reason code

The [pinned Partner OpenAPI](../../spec/official/openapi-2026-08-21.json),
reviewed against the [Partner export](https://partner.tradovate.com/openapi.json)
on 2026-12-28, defines the wire name and vocabulary of
`SetAdminAutoLiqAction.adminActionReasonCode`. The `AccountRiskStatus`
object allows additional properties. Its declared fields provide no
guarantee that the broker supplies a reason.

The generator retains an extra property of that name if it appears on a
status. It uses the pinned action code type. The observation has no setter,
is absent from debug values and is skipped in serialized output. It cannot
contribute to mutation success. Both absence and null mean no observation.
A present code must contain 1 to 128 UTF-8 bytes with no surrounding whitespace
or control characters. Unknown values within those bounds remain available
as `Unknown`. Invalid extras leave the status intact without a reason.
Only a quoted JSON scalar small enough to encode a bounded code is
decoded. A nested collection stays a single raw token under the transport
byte limit so its members cannot expand into an unbounded tree. Duplicate
keys are ambiguous and fail decoding.

Generation refuses a declared field of the same name or a restriction on
additional properties until the compatibility decision is reviewed. This
changes neither the pinned document nor the operation manifest.
