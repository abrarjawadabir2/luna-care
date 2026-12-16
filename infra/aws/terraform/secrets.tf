resource "aws_secretsmanager_secret" "lunacare_config" {
  name                    = "lunacare/${var.environment}/backend-config"
  description             = "Runtime credentials and configuration for LunaCare backend"
  recovery_window_in_days = 7

  tags = {
    Name = "lunacare-${var.environment}-backend-config"
  }
}

# Populate the container out of band once the production runtime is ready.
# Terraform must never put secret values in the plan or state.
