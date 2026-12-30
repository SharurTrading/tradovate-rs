<!--
SPDX-FileCopyrightText: 2026 Kevin Monaghan
SPDX-License-Identifier: MIT-0
-->

# Changelog

This project is pre-release. No release entries have been published.

## 0.4.0 (unreleased)

- Preserve an optional additional action reason code on account risk status
  reads. The observation has no builder setter and never serializes.

- Expose chart feed timing through `ChartSubscription::mode()` and the status
  of each bar batch through `BarPacket::status()`. Equality now includes these
  fields. Missing and null tags produce `Unspecified`. Unrecognized tags
  retain a bounded `ProviderCode` in `Unknown`. `ChartSubscription` now owns
  its mode and no longer implements `Copy`. Borrow it to access its fields
  or use `clone()` when another owned value is needed.
- Send `GET /auth/me` to the live REST host for the built-in demo endpoints. The
  demo host now refuses it, for demo sessions too. All other demo operations stay
  on the demo host.
- Decode the `userSessionStats` delta as `UserEntityBatch::UserSessionStats`. The
  venue pushes it whenever a session of the user opens; it was reported as an
  unsupported event, so opening a second socket ended the first one's continuity.
- Send a stop's trigger as `stopPrice` in single, OCO and OSO orders. The venue
  refuses it in `price`, which the Partner pages show, with HTTP 400.
- Deliver an unknown user-entity family by name without a continuity gap. Every
  fill brings such rows, so the account stream was reported lost on each one.
- Add `ModifyOrder::stop` to move a working stop's trigger in place.
- Send the ids of a multi-id query as one comma-separated value. The venue answers
  a repeated key with HTTP 404, so every `items` and `ldeps` request for more than
  one id failed.
- Use Jiff 1.0.3 for provider timestamps. Callers who use the exposed Jiff types
  use Jiff 1.x. Request and response timestamp encodings stay the same.
- Add `ClientBuilder::wall_clock` to supply the UTC source for authentication
  expiry checks and OAuth expiry calculation. Realtime timers remain monotonic.
- Reject leap-second timestamps to preserve distinct provider event instants.

- Add `RealtimeConnection::queued_event_count()` for an exact local retained FIFO
  prefix, including control and pending terminal events; keep `backlog()` as the
  separate venue-event lag observation.
- Continuity loss is reported at its FIFO source position without discarding valid
  suffix records. Remove recovery acknowledgement and batch publication epochs.
- Add `RealtimeConnection::retire(&mut self)` to stop producers while preserving
  the received bounded batch, correlated replies and drainable terminal evidence.
- Initial authentication/bootstrap validation, provider rate limits and actual
  transport retirement stay unchanged. Registry publication remains disabled.
