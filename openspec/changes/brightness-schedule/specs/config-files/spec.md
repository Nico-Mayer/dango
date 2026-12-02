# Spec Delta

## MODIFIED Requirements

### Requirement: An absent key means the default

In every user file, a key left out SHALL mean its built-in default. No file
SHALL have an empty value or placeholder that means "default" or "off". Two
kinds of key have no default and SHALL be required: the colour roles of a
theme file, since a theme has no default colours (see `themes`), and `latitude`,
`longitude`, and `curve` of `display.schedule` with `at` and `percent` of each
point, once that table is written (see `brightness-schedule`). The
`display.schedule` table itself MAY be left out, which means no schedule.

#### Scenario: A quicklink without a browser

- **WHEN** a quicklink entry has no `browser` key
- **THEN** it opens in the default browser

#### Scenario: A snippet without a keyword

- **WHEN** a snippet entry has no `keyword` key
- **THEN** the snippet has no keyword

#### Scenario: A theme without a role

- **WHEN** a theme file leaves out a colour role
- **THEN** the role takes no default and the theme is invalid

#### Scenario: A schedule without a location

- **WHEN** `config.toml` has a `display.schedule` table without `latitude`
- **THEN** the key takes no default and the file is invalid

#### Scenario: No schedule table

- **WHEN** `config.toml` has no `display.schedule` table
- **THEN** the file is valid and there is no schedule
