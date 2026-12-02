//! Read-only, revision-pinned processing metadata. No submit, retry or authority.
use super::*;
use ai_fence_contract::{
    application_run::InputKind,
    workload_offer::{valid_workload_role, WorkloadOffer},
};
impl ApplicationClient {
    /// Read the exact profile revision previously resolved by capabilities.
    /// Freeze returned consent metadata locally; admission rechecks authority.
    pub async fn workload_offer(
        &self,
        connection: &ManagedConnection,
        credential: &ServiceCredential,
        role: &str,
        profile_revision: u64,
    ) -> Result<WorkloadOffer, Error> {
        self.read_workload_offer(connection, credential, role, profile_revision, None)
            .await
    }

    /// Read consent metadata for one explicitly selected input kind.
    /// The server may reject a kind outside the operator's reviewed profile.
    pub async fn workload_offer_for_input(
        &self,
        connection: &ManagedConnection,
        credential: &ServiceCredential,
        role: &str,
        profile_revision: u64,
        input_kind: InputKind,
    ) -> Result<WorkloadOffer, Error> {
        self.read_workload_offer(
            connection,
            credential,
            role,
            profile_revision,
            Some(input_kind),
        )
        .await
    }

    async fn read_workload_offer(
        &self,
        connection: &ManagedConnection,
        credential: &ServiceCredential,
        role: &str,
        profile_revision: u64,
        input_kind: Option<InputKind>,
    ) -> Result<WorkloadOffer, Error> {
        self.validate_service_credential(connection, credential)?;
        if !valid_workload_role(role)
            || profile_revision == 0
            || connection
                .profiles
                .get(role)
                .is_none_or(|p| p.revision.is_some_and(|r| r != profile_revision))
        {
            return Err(Error::InvalidConfiguration);
        }
        let mut request = self
            .http
            .get(self.endpoint(&format!(
                "/api/v1/application-bindings/self/workloads/{role}/offer"
            ))?)
            .query(&[
                ("binding_revision", connection.binding_revision),
                ("profile_revision", profile_revision),
            ]);
        if let Some(kind) = input_kind {
            request = request.query(&[("input_kind", kind.as_str())]);
        }
        let response = request
            .bearer_auth(&credential.token)
            .send()
            .await
            .map_err(|_| Error::Transport)?;
        let value: WorkloadOffer = read_json(response).await?;
        value.validate().map_err(|_| Error::InvalidResponse)?;
        if !value.matches(connection, role, profile_revision) {
            return Err(Error::BindingMismatch);
        }
        if input_kind.is_some_and(|kind| value.input_kind != kind) {
            return Err(Error::InvalidResponse);
        }
        Ok(value)
    }
}
#[cfg(test)]
mod tests;
