"""Transport compatibility for authorized symbol projections."""

import unittest

from gol import GolProjection, validate_symbol_key


class ProjectionTest(unittest.TestCase):
    def test_selectors_and_duplicate_keys(self) -> None:
        """Selector validation cannot authorize a duplicate definition."""
        key = "mail.inbox::Message.body"
        self.assertEqual(validate_symbol_key(key), key)
        with self.assertRaises(ValueError):
            validate_symbol_key("mail..inbox::Message")

        symbol = dict(key=key, name="body", kind="field", version="1.0.0")
        fields = dict(tenantId="tenant:alpha", ontologyId="mail",
                      ontologyVersion="1", sourceRevision="abc", generationId="g")
        value = GolProjection.model_validate(dict(fields, symbols=[symbol]))
        self.assertEqual(value.tenant_id, "alpha")
        self.assertIsNotNone(value.symbol(key))
        with self.assertRaises(ValueError):
            GolProjection.model_validate(dict(fields, symbols=[symbol, symbol]))
