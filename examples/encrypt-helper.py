#!/usr/bin/env python3
"""
Helper script to generate encrypted data for dping curl requests.

Usage:
    python3 encrypt-helper.py --key "your-secret-key" --params '{"type":"ping","target":"example.com","count":"1"}'
    
Output:
    Base64-encoded encrypted data suitable for POST /api requests
"""

import argparse
import json
import base64
import os
import sys

try:
    from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
except ImportError:
    print("Error: cryptography package not installed")
    print("Install with: pip install cryptography")
    sys.exit(1)


def derive_key(key_str: str) -> bytes:
    """Derive a 32-byte key from user-provided key string"""
    key_bytes = key_str.encode('utf-8')
    if len(key_bytes) >= 32:
        return key_bytes[:32]
    else:
        # Repeat key to fill 32 bytes
        repeated = (key_bytes * (32 // len(key_bytes) + 1))[:32]
        return repeated


def encrypt_data(key_str: str, plaintext: bytes) -> bytes:
    """
    Encrypt data using ChaCha20-Poly1305
    
    Returns: nonce (12 bytes) + ciphertext + tag (16 bytes)
    """
    key = derive_key(key_str)
    nonce = os.urandom(12)  # 12-byte random nonce
    
    chacha = ChaCha20Poly1305(key)
    ciphertext = chacha.encrypt(nonce, plaintext, None)
    
    return nonce + ciphertext


def main():
    parser = argparse.ArgumentParser(description='Generate encrypted data for dping')
    parser.add_argument('--key', required=True, help='Encryption key')
    parser.add_argument('--params', required=True, help='JSON parameters')
    parser.add_argument('--endpoint', default='localhost:6666', help='Server endpoint')
    
    args = parser.parse_args()
    
    # Parse params
    try:
        params = json.loads(args.params)
    except json.JSONDecodeError as e:
        print(f"Error: Invalid JSON: {e}")
        sys.exit(1)
    
    # Serialize to JSON
    plaintext = json.dumps(params).encode('utf-8')
    
    # Encrypt
    encrypted = encrypt_data(args.key, plaintext)
    
    # Base64 encode
    encoded = base64.b64encode(encrypted).decode('utf-8')
    
    # Generate curl command
    curl_cmd = f'''curl -X POST http://{args.endpoint}/api \\
  -H "Content-Type: application/json" \\
  -H "X-Enc: chacha20" \\
  -d '{{"data": "{encoded}"}}'
'''
    
    print("Encrypted data (base64):")
    print(encoded)
    print()
    print("Curl command:")
    print(curl_cmd)


if __name__ == '__main__':
    main()
