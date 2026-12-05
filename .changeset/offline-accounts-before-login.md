---
default: minor
---

# Added standalone offline accounts that can be created before Microsoft sign-in

Offline accounts no longer require a Microsoft account to exist first:
they can be added from onboarding (before any login) with **Continue
without signing in**, from Settings, they become the default account
when they are the first account, and they can be selected and launched
standalone. Both entry points now share one dialog that previews the
UUID, explains invalid or duplicate usernames up front, and cannot
double-submit. The account list also keeps a stable order between
launches, and the control center no longer reports a signed-out or
failed-to-read account as "Microsoft Account required".
