<%@ page import="com.example.User" %>
<html>
<body>
  <%
    User user = userService.findById(request.getId());
    if (user.isActive()) {
      userService.updateLastLogin(user.getId());
    }
  %>
  <h1>Welcome, <%= user.getName() %></h1>
  <p>EL sample: ${user.email}</p>
</body>
</html>