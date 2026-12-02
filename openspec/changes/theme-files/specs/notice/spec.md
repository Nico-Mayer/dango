# Spec Delta

## MODIFIED Requirements

### Requirement: The notice is a pill with a dot and one line

The notice SHALL look like a ticker on its own: a success dot or a failure dot, as
the ticker uses, followed by one line of text, in a rounded pill that fits its
text up to the ticker's width. Every colour, size, and radius SHALL come from the
theme `themes` selects. Its text SHALL follow the same copy rules as a ticker's.
Assistive technology SHALL be told the text and whether it reports a failure.

#### Scenario: A failure notice

- **WHEN** the notice reports a failure
- **THEN** it shows the danger dot and the failure's one sentence

#### Scenario: A success notice

- **WHEN** the notice reports a copy
- **THEN** it shows a dot in the done role and "Copied to clipboard"

#### Scenario: The notice follows the active theme

- **WHEN** the config has no `theme` setting and the operating system switches
  between dark and light
- **THEN** the next notice uses the matching theme values
