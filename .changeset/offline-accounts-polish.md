---
default: minor
---

# Offline accounts: one shared dialog, stable account order, correct account states

The "Add offline account" dialog is now shared by onboarding and Settings,
previews the UUID and explains invalid or duplicate usernames before you
press Add, cannot be submitted twice, and no longer flashes an old error
when reopened. Offline adds show a notification like Microsoft adds do.
The account list keeps the same order between launches. A signed-out
account in the control center is shown as signed out instead of as
signed in, and an account read that fails is no longer presented as
"not signed in".
