"""Authorized GOL transport projections; Rust remains the semantic authority."""

from __future__ import annotations

from enum import StrEnum

from pydantic import (
    BaseModel,
    ConfigDict,
    Field,
    JsonValue,
    field_validator,
    model_validator,
)

from .identity import normalize_tenant_id, validate_symbol_key


class Transport(BaseModel):
    """Rejects unexpected fields at the security transport boundary."""

    model_config = ConfigDict(
        extra="forbid",
        frozen=True,
        populate_by_name=True,
        hide_input_in_errors=True,
    )


class GolSymbolKind(StrEnum):
    """Carries canonical categories without duplicating semantic analysis."""

    ENTITY = "entity"
    RELATION = "relation"
    FIELD = "field"
    ATTRIBUTE = "attribute"
    STRUCT = "struct"
    ENUM = "enum"
    TYPE = "type"
    INVARIANT = "invariant"
    DERIVE = "derive"
    VIEW = "view"
    ACTION = "action"


class AuthorizedSymbol(Transport):
    """Only metadata admitted by the shared Rust reader crosses this boundary."""

    key: str = Field(max_length=512)
    name: str = Field(min_length=1, max_length=128)
    kind: GolSymbolKind
    version: str = Field(min_length=1, max_length=128)
    references: tuple[str, ...] = Field(default=(), max_length=1024)
    properties: dict[str, JsonValue] = Field(
        default_factory=dict, max_length=1024
    )
    roles: dict[str, str] = Field(default_factory=dict, max_length=64)

    @field_validator("key")
    @classmethod
    def symbol_key(cls, value: str) -> str:
        return validate_symbol_key(value)


class GolProjection(Transport):
    """A data projection never conveys a grant to execute another operation."""

    tenant_id: str = Field(alias="tenantId")
    ontology_id: str = Field(alias="ontologyId", min_length=1, max_length=128)
    ontology_version: str = Field(
        alias="ontologyVersion", min_length=1, max_length=128
    )
    source_revision: str = Field(
        alias="sourceRevision", min_length=1, max_length=128
    )
    generation_id: str = Field(
        alias="generationId", min_length=1, max_length=128
    )
    symbols: tuple[AuthorizedSymbol, ...] = Field(default=(), max_length=4096)
    schemas: dict[str, dict[str, JsonValue]] = Field(
        default_factory=dict, max_length=1024
    )

    @field_validator("tenant_id")
    @classmethod
    def tenant(cls, value: str) -> str:
        return normalize_tenant_id(value)

    @model_validator(mode="after")
    def unique_symbols(self) -> GolProjection:
        if len({symbol.key for symbol in self.symbols}) != len(self.symbols):
            raise ValueError("Duplicate authorized GOL symbol")
        return self

    def symbol(self, key: str) -> AuthorizedSymbol | None:
        """Lookup does not resolve modules or expand the reference graph."""
        return next(
            (symbol for symbol in self.symbols if symbol.key == key), None
        )
