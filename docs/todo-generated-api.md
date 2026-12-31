# TernScript project documentation

Project: `todo`

Target: `native-linux-x86_64`

Generated from resolved types and contracts; no application code was executed.

## Records

```tern
struct Action {
    action: Int
}
```
```tern
struct Dashboard {
    total: Int
    pending: Int
    completed: Int
    states: Array<Int,8>
}
```

## Functions

- `fn valid_id(id: Int) -> Bool`
- `fn slot_state(id: Int) -> Int`
  - Effects: database.memory
- `fn save(id: Int, title: Text) -> Text`
  - Effects: database.memory, memory.text
- `fn load(id: Int) -> Text`
  - Effects: database.memory, memory.text
- `fn command(id: Int, body: Action) -> Int`
  - Effects: database.memory
- `fn dashboard(id: Int) -> Dashboard`
  - Effects: database.memory

## Required capabilities

- `network.listen`
- `database.memory`
- `memory.text`
- `database.store`
- `database.admin`

## Generated HTTP contracts

```json
{
  "endpoints": [
    {
      "expression": 149,
      "handler": "save",
      "method": "POST",
      "path": "/todo/{id}",
      "pathParameters": {
        "id": {
          "maximum": 9223372036854775807,
          "minimum": 0,
          "type": "integer"
        }
      },
      "port": 8110,
      "requestBody": {
        "additionalProperties": false,
        "properties": {
          "text": {
            "type": "string"
          }
        },
        "required": [
          "text"
        ],
        "type": "object"
      },
      "response": {
        "type": "string"
      },
      "status": 200
    },
    {
      "expression": 152,
      "handler": "load",
      "method": "GET",
      "path": "/todo/{id}",
      "pathParameters": {
        "id": {
          "maximum": 9223372036854775807,
          "minimum": 0,
          "type": "integer"
        }
      },
      "port": 8110,
      "requestBody": null,
      "response": {
        "type": "string"
      },
      "status": 200
    },
    {
      "expression": 155,
      "handler": "slot_state",
      "method": "GET",
      "path": "/state/{id}",
      "pathParameters": {
        "id": {
          "maximum": 9223372036854775807,
          "minimum": 0,
          "type": "integer"
        }
      },
      "port": 8110,
      "requestBody": null,
      "response": {
        "maximum": 9223372036854775807,
        "minimum": -9223372036854775808,
        "type": "integer",
        "x-tern-integer-bits": 64
      },
      "status": 200
    },
    {
      "expression": 158,
      "handler": "command",
      "method": "POST",
      "path": "/state/{id}",
      "pathParameters": {
        "id": {
          "maximum": 9223372036854775807,
          "minimum": 0,
          "type": "integer"
        }
      },
      "port": 8110,
      "requestBody": {
        "additionalProperties": false,
        "properties": {
          "action": {
            "maximum": 9223372036854775807,
            "minimum": -9223372036854775808,
            "type": "integer",
            "x-tern-integer-bits": 64
          }
        },
        "required": [
          "action"
        ],
        "type": "object"
      },
      "response": {
        "maximum": 9223372036854775807,
        "minimum": -9223372036854775808,
        "type": "integer",
        "x-tern-integer-bits": 64
      },
      "status": 200
    },
    {
      "expression": 161,
      "handler": "dashboard",
      "method": "GET",
      "path": "/summary/{id}",
      "pathParameters": {
        "id": {
          "maximum": 9223372036854775807,
          "minimum": 0,
          "type": "integer"
        }
      },
      "port": 8110,
      "requestBody": null,
      "response": {
        "additionalProperties": false,
        "properties": {
          "completed": {
            "maximum": 9223372036854775807,
            "minimum": -9223372036854775808,
            "type": "integer",
            "x-tern-integer-bits": 64
          },
          "pending": {
            "maximum": 9223372036854775807,
            "minimum": -9223372036854775808,
            "type": "integer",
            "x-tern-integer-bits": 64
          },
          "states": {
            "items": {
              "maximum": 9223372036854775807,
              "minimum": -9223372036854775808,
              "type": "integer",
              "x-tern-integer-bits": 64
            },
            "maxItems": 8,
            "minItems": 8,
            "type": "array"
          },
          "total": {
            "maximum": 9223372036854775807,
            "minimum": -9223372036854775808,
            "type": "integer",
            "x-tern-integer-bits": 64
          }
        },
        "required": [
          "total",
          "pending",
          "completed",
          "states"
        ],
        "type": "object"
      },
      "status": 200
    }
  ],
  "jsonSchemaDialect": "https://json-schema.org/draft/2020-12/schema",
  "schemaVersion": 1
}
```
