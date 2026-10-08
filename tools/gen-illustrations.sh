#!/usr/bin/env bash
set -euo pipefail

PROMPTS_DIR="tools/prompts"
ASSETS_DIR="assets"

generate_svg() {
    local prompt_file="$1"
    local output_file="$2"
    local theme="${3:-light}"

    if [ ! -f "$prompt_file" ]; then
        echo "Error: Prompt file '$prompt_file' not found." >&2
        return 1
    fi

    local prompt
    prompt=$(cat "$prompt_file")
    prompt="$prompt"$'\n'"Generate the $theme theme version conforming strictly to the contract."

    echo "Generating $output_file via agy ($theme theme)..."
    local raw
    raw=$(agy -p "$prompt" --model gemini-3.8-flash --effort high --disable-slash-commands)

    # Extract SVG
    local svg
    svg=$(echo "$raw" | sed -n '/<svg/,/<\/svg>/p')
    if [ -z "$svg" ]; then
        echo "Error: no valid SVG returned for $output_file" >&2
        return 1
    fi

    mkdir -p "$(dirname "$output_file")"
    echo "$svg" > "$output_file"
    echo "Saved to $output_file ($(wc -c < "$output_file" | tr -d ' ') bytes)"
}

export -f generate_svg

main() {
    case "${1:-all}" in
        generate)
            if [ "$#" -lt 3 ]; then
                echo "Usage: $0 generate <prompt_file> <output_file> [light|dark]" >&2
                exit 1
            fi
            generate_svg "$2" "$3" "${4:-light}"
            ;;
        validate)
            echo "Running illustration contract test..."
            cargo test --test illustration_contract
            ;;
        all)
            echo "MacCare illustration pipeline ready."
            echo "Run '$0 generate <prompt> <output> [theme]' to generate an asset using agy."
            echo "Run '$0 validate' to verify all assets satisfy the strict contract test."
            ;;
        *)
            echo "Unknown command: $1" >&2
            echo "Commands: generate, validate, all" >&2
            exit 1
            ;;
    esac
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
    main "$@"
fi
