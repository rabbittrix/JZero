<%@ page isErrorPage="true" import="com.example.Support" %>
<html>
<body>
  <h1>Something went wrong</h1>
  <p><%= exception.getMessage() %></p>
  <p>Reference: ${Support.ticketId(pageContext)}</p>
</body>
</html>